//! Tauri backend. The stat engine is single-threaded (Rc-based VM), so worker
//! threads own it and commands talk to them over channels. Every request is
//! journaled to `<cache dir>/dr-planner/app.log` (see dr_core::debuglog).
//! The game data comes from the player's installation: see `gamesetup`.

pub mod gamesetup;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Instant;

use dr_core::catalog::Catalog;
use dr_core::debuglog;
use dr_core::gamedata::GameData;
use dr_core::history::{self, Snapshot};
use dr_core::inventory::Container;
use dr_core::session;
use dr_core::planner::{BuildInput, Candidate, CharacterView, Impact, Planner, Probe, SaveEntry, StatsView, default_save_dir, list_saves};
use dr_core::v2::optimize::{Optimize2, OptimizeOpts};
use dr_core::v2::planner::{BuildInput2, Candidate2, CharacterView2, Container2, Impact2, Probe2, StatsView2};
use dr_core::v2::{Catalog2, GameData2, Planner2};
use serde::Serialize;

type Reply<T> = Sender<Result<T, String>>;

/// Requests of the oath generation (data FORMAT 4), served by the native v2 engine.
enum Req2 {
    /// Catalog in a language (None: the loaded one); switches the worker's planner to it.
    Catalog(Option<String>, Reply<Catalog2>),
    Open(String, Reply<CharacterView2>),
    /// Stats of a build; opens `save` first if it is not the loaded one.
    Compute(String, BuildInput2, Reply<StatsView2>),
    Analyze(String, BuildInput2, Vec<Probe2>, Reply<Vec<Impact2>>),
    Inventory(String, Reply<Vec<Container2>>),
    EvaluateItems(String, BuildInput2, Vec<Candidate2>, Reply<Vec<Impact2>>),
    Optimize(String, BuildInput2, OptimizeOpts, Reply<Optimize2>),
}

enum Req {
    V2(Req2),
    Catalog(Reply<Catalog>),
    Saves(Reply<Vec<SaveEntry>>),
    Open(String, Reply<CharacterView>),
    Compute(BuildInput, Reply<StatsView>),
    /// Stat impact analysis; opens `save` first if it is not the loaded one.
    Analyze(String, BuildInput, Vec<Probe>, Reply<Vec<Impact>>),
    /// Reloads the game texts in another language (locres folder name).
    SetLanguage(String, Reply<Catalog>),
    /// Snapshots every character whose save changed; returns the keys that got a new entry.
    HistoryCapture(Reply<Vec<String>>),
    /// Reloads the game data (after an extraction), in the current language.
    Reload(Reply<()>),
    /// Inventory and stash tabs of a save.
    Inventory(String, Reply<Vec<Container>>),
    /// What each item would change in the build; opens `save` first if it is not the loaded one.
    EvaluateItems(String, BuildInput, Vec<Candidate>, Reply<Vec<Impact>>),
}

/// Main worker (interactive calls) and a second one for the slower impact analysis and the
/// history captures, so recomputing stats never waits behind them.
struct Worker(Mutex<Sender<Req>>, Mutex<Sender<Req>>);

/// Error of every call that needs game data while none is extracted (the UI shows the setup screen).
const NO_DATA: &str = "game data not extracted yet";

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Runs a request handler; a panic is journaled and returned as an error instead of
/// killing the worker thread.
fn guarded<T>(src: &str, what: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let t = Instant::now();
    let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
        Err(format!("panic in {what}: {msg}"))
    });
    if let Err(e) = &r {
        debuglog::error(src, &format!("{what} failed after {:.0} ms: {e}", ms(t)));
    }
    r
}

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// Game data, catalog and planner for one language. Game data lives for the whole run
/// (the planner borrows it): each language is loaded at most once per worker.
fn load_language(name: &str, lang: &str, cache: &mut HashMap<String, &'static GameData>) -> Result<(Catalog, Planner<'static>), String> {
    let t = Instant::now();
    let root = gamesetup::data_root().ok_or(NO_DATA)?;
    let gd = match cache.get(lang) {
        Some(gd) => *gd,
        None => {
            let gd: &'static GameData = Box::leak(Box::new(GameData::load(&root, lang).map_err(err)?));
            cache.insert(lang.to_string(), gd);
            gd
        }
    };
    let catalog = Catalog::build(gd).map_err(err)?;
    let planner = Planner::new(gd, &catalog).map_err(err)?;
    debuglog::info(name, &format!("game data ({lang}) loaded in {:.0} ms (build {}, root {})", ms(t), catalog.build, root.display()));
    Ok((catalog, planner))
}

/// Whether the data in use is of the oath generation (FORMAT 4): the v2 engine serves it, the v1 one cannot.
fn root_is_v2() -> bool {
    gamesetup::data_root().is_some_and(|r| dr_core::v2::is_v2(&r))
}

/// Generation 2 game data per language, shared by both workers (read-only once loaded, and leaked: the
/// planners borrow it for the whole run). Cleared when the data is extracted again.
static V2_DATA: Mutex<Option<HashMap<String, &'static GameData2>>> = Mutex::new(None);

fn v2_data(name: &str, lang: &str) -> Result<&'static GameData2, String> {
    let mut cache = V2_DATA.lock().map_err(|e| e.to_string())?;
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some(gd) = cache.get(lang) {
        return Ok(gd);
    }
    let t = Instant::now();
    let root = gamesetup::data_root().ok_or(NO_DATA)?;
    let gd: &'static GameData2 = Box::leak(Box::new(GameData2::load(&root, lang).map_err(err)?));
    debuglog::info(name, &format!("v2 game data ({lang}) loaded in {:.0} ms (build {}, root {})", ms(t), gd.build, root.display()));
    cache.insert(lang.to_string(), gd);
    Ok(gd)
}

/// A worker's v2 side: catalog and planner of one language, and the save the planner holds.
struct V2 {
    lang: String,
    catalog: Catalog2,
    planner: Planner2<'static>,
    opened: String,
}

impl V2 {
    /// The state in `lang` (None: the current one, else French like v1), loaded on first use.
    fn get<'a>(name: &str, v2: &'a mut Option<V2>, lang: Option<&str>) -> Result<&'a mut V2, String> {
        let want = lang.map(str::to_string).or_else(|| v2.as_ref().map(|s| s.lang.clone())).unwrap_or_else(|| "fr".into());
        if v2.as_ref().is_none_or(|s| s.lang != want) {
            let gd = v2_data(name, &want)?;
            *v2 = Some(V2 { lang: want, catalog: Catalog2::build(gd), planner: Planner2::new(gd), opened: String::new() });
        }
        Ok(v2.as_mut().expect("set above"))
    }

    /// The planner with `save` loaded (opened again only when another save is loaded).
    fn planner<'a>(name: &str, v2: &'a mut Option<V2>, save: &str) -> Result<&'a mut Planner2<'static>, String> {
        let s = V2::get(name, v2, None)?;
        if s.opened != save {
            s.planner.open(save.as_ref()).map_err(err)?;
            s.opened = save.to_string();
        }
        Ok(&mut s.planner)
    }
}

fn handle_v2(name: &str, v2: &mut Option<V2>, req: Req2) {
    if !root_is_v2() {
        let no = || "the data in use is not of the oath generation (FORMAT 4)".to_string();
        // Each reply channel has its own type: one send per arm.
        match req {
            Req2::Catalog(_, r) => drop(r.send(Err(no()))),
            Req2::Open(_, r) => drop(r.send(Err(no()))),
            Req2::Compute(_, _, r) => drop(r.send(Err(no()))),
            Req2::Analyze(_, _, _, r) => drop(r.send(Err(no()))),
            Req2::Inventory(_, r) => drop(r.send(Err(no()))),
            Req2::EvaluateItems(_, _, _, r) => drop(r.send(Err(no()))),
            Req2::Optimize(_, _, _, r) => drop(r.send(Err(no()))),
        }
        return;
    }
    match req {
        Req2::Catalog(lang, r) => {
            let res = guarded(name, "v2 catalog", || V2::get(name, v2, lang.as_deref()).map(|s| s.catalog.clone()));
            let _ = r.send(res);
        }
        Req2::Open(path, r) => {
            let t = Instant::now();
            let res = guarded(name, &format!("v2 open {path}"), || {
                let s = V2::get(name, v2, None)?;
                let c = s.planner.open(path.as_ref()).map_err(err)?;
                s.opened = path.clone();
                Ok(c)
            });
            if let Ok(c) = &res {
                debuglog::info(name, &format!("opened {} lvl {} ({}) in {:.0} ms: {path}", c.name, c.level, c.race, ms(t)));
            }
            let _ = r.send(res);
        }
        Req2::Compute(save, b, r) => {
            let res = guarded(name, "v2 compute", || V2::planner(name, v2, &save)?.compute(&b).map_err(err));
            if let Ok(s) = &res
                && s.elapsed_ms > 200.0
            {
                debuglog::info(name, &format!("v2 compute {:.0} ms", s.elapsed_ms));
            }
            let _ = r.send(res);
        }
        Req2::Analyze(save, b, probes, r) => {
            let t = Instant::now();
            let n = probes.len();
            let res = guarded(name, "v2 analyze", || V2::planner(name, v2, &save)?.analyze(&b, &probes).map_err(err));
            if res.is_ok() {
                debuglog::info(name, &format!("v2: analyzed {n} stats in {:.0} ms", ms(t)));
            }
            let _ = r.send(res);
        }
        Req2::Inventory(path, r) => {
            let res = guarded(name, &format!("v2 inventory {path}"), || V2::get(name, v2, None)?.planner.inventory(path.as_ref()).map_err(err));
            let _ = r.send(res);
        }
        Req2::EvaluateItems(save, b, items, r) => {
            let t = Instant::now();
            let n = items.len();
            let res = guarded(name, "v2 evaluate items", || V2::planner(name, v2, &save)?.evaluate_items(&b, &items).map_err(err));
            if res.is_ok() {
                debuglog::info(name, &format!("v2: evaluated {n} items in {:.0} ms", ms(t)));
            }
            let _ = r.send(res);
        }
        Req2::Optimize(save, b, opts, r) => {
            let res = guarded(name, "v2 optimize", || {
                // Names of the results in the asked language (the state of another language is loaded first).
                if let Some(lang) = opts.lang.as_deref() {
                    V2::get(name, v2, Some(lang))?;
                }
                V2::planner(name, v2, &save)?.optimize(&b, &opts).map_err(err)
            });
            if let Ok(o) = &res {
                debuglog::info(name, &format!("v2: optimized ({} builds measured{}) in {:.0} ms", o.evaluated, if o.truncated { ", capped" } else { "" }, o.elapsed_ms));
            }
            let _ = r.send(res);
        }
    }
}

fn spawn_worker(name: &'static str) -> Sender<Req> {
    let (tx, rx) = channel::<Req>();
    thread::spawn(move || {
        let mut cache = HashMap::new();
        let mut lang = "fr".to_string();
        // Data of the oath generation has no v1 tables: only the v2 side (loaded on first use) serves it.
        let (mut catalog, mut planner) = if root_is_v2() {
            debuglog::info(name, "generation 2 data (FORMAT 4): the v1 engine is not loaded");
            (None, None)
        } else {
            match load_language(name, &lang, &mut cache) {
                Ok((c, p)) => (Some(c), Some(p)),
                Err(e) => {
                    debuglog::error(name, &format!("loading game data failed: {e}"));
                    (None, None)
                }
            }
        };
        let mut v2: Option<V2> = None;
        let missing = || NO_DATA.to_string();
        let mut opened = String::new();
        let mut seen = HashMap::new();
        for req in rx {
            match req {
                Req::V2(r) => handle_v2(name, &mut v2, r),
                Req::Catalog(r) => {
                    let _ = r.send(catalog.clone().ok_or_else(missing));
                }
                Req::Saves(r) => {
                    let _ = r.send(guarded(name, "list saves", || list_saves(&default_save_dir()).map_err(err)));
                }
                Req::Open(path, r) => {
                    let t = Instant::now();
                    let res = guarded(name, &format!("open {path}"), || match planner.as_mut() {
                        Some(p) => p.open(path.as_ref()).map_err(err),
                        None => Err(missing()),
                    });
                    if let Ok(c) = &res {
                        debuglog::info(name, &format!("opened {} lvl {} ({}) in {:.0} ms: {path}", c.name, c.level, c.race, ms(t)));
                    }
                    let _ = r.send(res);
                    opened = path;
                }
                Req::Compute(b, r) => {
                    let res = guarded(name, "compute", || match planner.as_mut() {
                        Some(p) => p.compute(&b).map_err(err),
                        None => Err(missing()),
                    });
                    if let Ok(s) = &res {
                        // Only noteworthy computes: slow or close to the step limit.
                        if s.elapsed_ms > 200.0 || s.steps * 2 > s.max_steps {
                            debuglog::info(name, &format!("compute {:.0} ms, steps {}/{}, missing {}", s.elapsed_ms, s.steps, s.max_steps, s.missing.len()));
                        }
                    }
                    let _ = r.send(res);
                }
                Req::Analyze(save, b, probes, r) => {
                    let t = Instant::now();
                    let n = probes.len();
                    let res = guarded(name, "analyze", || match planner.as_mut() {
                        Some(p) => {
                            if opened != save {
                                p.open(save.as_ref()).map_err(err)?;
                                opened = save.clone();
                            }
                            p.analyze(&b, &probes).map_err(err)
                        }
                        None => Err(missing()),
                    });
                    if res.is_ok() {
                        debuglog::info(name, &format!("analyzed {n} stats in {:.0} ms", ms(t)));
                    }
                    let _ = r.send(res);
                }
                Req::SetLanguage(l, r) => {
                    let res = guarded(name, &format!("language {l}"), || load_language(name, &l, &mut cache));
                    let reply = res.map(|(c, p)| {
                        catalog = Some(c.clone());
                        planner = Some(p);
                        lang = l;
                        // The new planner has no character: the UI reopens its save.
                        opened.clear();
                        c
                    });
                    let _ = r.send(reply);
                }
                Req::Inventory(path, r) => {
                    let t = Instant::now();
                    let res = guarded(name, &format!("inventory {path}"), || match planner.as_ref() {
                        Some(p) => p.inventory(path.as_ref()).map_err(err),
                        None => Err(missing()),
                    });
                    if let Ok(c) = &res {
                        debuglog::info(name, &format!("inventory: {} tabs, {} items in {:.0} ms", c.len(), c.iter().map(|c| c.items.len()).sum::<usize>(), ms(t)));
                    }
                    let _ = r.send(res);
                }
                Req::EvaluateItems(save, b, items, r) => {
                    let t = Instant::now();
                    let n = items.len();
                    let res = guarded(name, "evaluate items", || match planner.as_mut() {
                        Some(p) => {
                            if opened != save {
                                p.open(save.as_ref()).map_err(err)?;
                                opened = save.clone();
                            }
                            p.evaluate_items(&b, &items).map_err(err)
                        }
                        None => Err(missing()),
                    });
                    if res.is_ok() {
                        debuglog::info(name, &format!("evaluated {n} items in {:.0} ms", ms(t)));
                    }
                    let _ = r.send(res);
                }
                Req::Reload(r) => {
                    // New data: the cached languages are from the previous extraction.
                    cache.clear();
                    v2 = None;
                    if let Ok(mut c) = V2_DATA.lock() {
                        *c = None;
                    }
                    opened.clear();
                    seen.clear();
                    // The new data may be of the other generation: the v2 side loads on its first request.
                    let reply = if root_is_v2() {
                        catalog = None;
                        planner = None;
                        Ok(())
                    } else {
                        guarded(name, "reload game data", || load_language(name, &lang, &mut cache)).map(|(c, p)| {
                            catalog = Some(c);
                            planner = Some(p);
                        })
                    };
                    let _ = r.send(reply);
                }
                Req::HistoryCapture(r) => {
                    let t = Instant::now();
                    let res = guarded(name, "history capture", || {
                        let p = planner.as_mut().ok_or_else(missing)?;
                        let mut added = Vec::new();
                        for s in list_saves(&default_save_dir()).map_err(err)? {
                            let path = PathBuf::from(&s.path);
                            let key = history::save_key(&path);
                            match history::capture(p, &path, &key, &mut seen) {
                                Ok(true) => added.push(key),
                                Ok(false) => {}
                                Err(e) => debuglog::error(name, &format!("history of {}: {e:#}", s.path)),
                            }
                            if let Err(e) = session::record(&path) {
                                debuglog::error(name, &format!("session journal of {}: {e:#}", s.path));
                            }
                        }
                        // Captures open saves: the next analysis reopens its own.
                        opened.clear();
                        Ok(added)
                    });
                    if let Ok(a) = &res {
                        if !a.is_empty() {
                            debuglog::info(name, &format!("history: {} new snapshot(s) in {:.0} ms", a.len(), ms(t)));
                        }
                    }
                    let _ = r.send(res);
                }
            }
        }
    });
    tx
}

fn send<T>(to: &Mutex<Sender<Req>>, make: impl FnOnce(Reply<T>) -> Req) -> Result<T, String> {
    let (tx, rx) = channel();
    to.lock().map_err(|e| e.to_string())?.send(make(tx)).map_err(|e| format!("worker unavailable: {e}"))?;
    rx.recv().map_err(|e| format!("worker stopped: {e}"))?
}

#[tauri::command]
async fn catalog(w: tauri::State<'_, Worker>) -> Result<Catalog, String> {
    send(&w.0, Req::Catalog)
}

#[tauri::command]
async fn saves(w: tauri::State<'_, Worker>) -> Result<Vec<SaveEntry>, String> {
    send(&w.0, Req::Saves)
}

#[tauri::command]
async fn open_save(w: tauri::State<'_, Worker>, path: String) -> Result<CharacterView, String> {
    send(&w.0, |r| Req::Open(path, r))
}

#[tauri::command]
async fn compute(w: tauri::State<'_, Worker>, build: BuildInput) -> Result<StatsView, String> {
    send(&w.0, |r| Req::Compute(build, r))
}

#[tauri::command]
async fn analyze(w: tauri::State<'_, Worker>, save: String, build: BuildInput, probes: Vec<Probe>) -> Result<Vec<Impact>, String> {
    send(&w.1, |r| Req::Analyze(save, build, probes, r))
}

/// Both workers switch language; the main one's catalog is returned.
#[tauri::command]
async fn set_language(w: tauri::State<'_, Worker>, lang: String) -> Result<Catalog, String> {
    // The analysis worker switches when it is free (it may be analysing): its results do not
    // depend on the language, so the reply does not wait for it.
    let (tx, _rx) = channel();
    w.1.lock().map_err(|e| e.to_string())?.send(Req::SetLanguage(lang.clone(), tx)).map_err(|e| format!("worker unavailable: {e}"))?;
    send(&w.0, |r| Req::SetLanguage(lang, r))
}

#[tauri::command]
async fn history_capture(w: tauri::State<'_, Worker>) -> Result<Vec<String>, String> {
    send(&w.1, Req::HistoryCapture)
}

/// Snapshots of the character whose save is `save`, oldest first.
#[tauri::command]
fn history(save: String) -> Result<Vec<Snapshot>, String> {
    history::load(&history::save_key(save.as_ref())).map_err(err)
}

/// Session journal of the character whose save is `save` (oldest first), after recording the save if it changed.
#[tauri::command]
async fn session(save: String) -> Result<Vec<session::Snapshot>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(&save);
        let t = Instant::now();
        if session::record(&path).map_err(err)? {
            debuglog::info("app", &format!("session: save read in {:.0} ms", ms(t)));
        }
        Ok(session::load(&history::save_key(&path)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// How this copy of the app can update itself: `installer` (Windows, installed with the setup: the updater runs
/// the new setup), `appimage` (Linux AppImage), `bundle` (macOS app), or `manual` (the Windows zip, the .deb and
/// .rpm packages: the player downloads the new version).
#[tauri::command]
fn update_mode() -> &'static str {
    let exe = std::env::current_exe().unwrap_or_default();
    if cfg!(target_os = "windows") {
        // The NSIS setup leaves its uninstaller next to the app.
        if exe.with_file_name("uninstall.exe").is_file() { "installer" } else { "manual" }
    } else if cfg!(target_os = "macos") {
        if exe.to_string_lossy().contains(".app/Contents/MacOS/") { "bundle" } else { "manual" }
    } else if std::env::var_os("APPIMAGE").is_some() {
        "appimage"
    } else {
        "manual"
    }
}

#[tauri::command]
fn prefs() -> std::collections::BTreeMap<String, String> {
    dr_core::setup::prefs()
}

#[tauri::command]
fn set_prefs(prefs: std::collections::BTreeMap<String, Option<String>>) -> Result<(), String> {
    dr_core::setup::set_prefs(prefs).map_err(err)
}

#[tauri::command]
fn run_book(save: String) -> session::RunBook {
    session::book(&history::save_key(save.as_ref()))
}

#[tauri::command]
fn set_run_note(save: String, id: String, note: session::RunNote) -> Result<session::RunBook, String> {
    session::set_note(&history::save_key(save.as_ref()), &id, note).map_err(err)
}

#[tauri::command]
fn set_farm_level(save: String, since: f64, level: i64) -> Result<session::RunBook, String> {
    session::set_level(&history::save_key(save.as_ref()), since, level).map_err(err)
}

/// Journals every save the game writes, while the app runs: a run starts with three saves in about 20 seconds,
/// and each overwrites the previous one, so the folder is checked every 2 seconds (file times only).
fn spawn_session_watch() {
    thread::spawn(|| {
        let mut seen = HashMap::new();
        loop {
            for (path, r) in session::watch(&default_save_dir(), &mut seen) {
                match r {
                    Ok(true) => debuglog::info("session", &format!("journaled {}", path.display())),
                    Ok(false) => {}
                    Err(e) => debuglog::error("session", &format!("{}: {e:#}", path.display())),
                }
            }
            thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

#[tauri::command]
async fn inventory(w: tauri::State<'_, Worker>, save: String) -> Result<Vec<Container>, String> {
    send(&w.0, |r| Req::Inventory(save, r))
}

#[tauri::command]
async fn evaluate_items(w: tauri::State<'_, Worker>, save: String, build: BuildInput, items: Vec<Candidate>) -> Result<Vec<Impact>, String> {
    send(&w.1, |r| Req::EvaluateItems(save, build, items, r))
}

/// Game generation of the data in use: 2 for the oath generation (data FORMAT 4, native v2 engine), else 1.
#[tauri::command]
fn generation() -> u8 {
    if root_is_v2() { 2 } else { 1 }
}

#[tauri::command]
async fn v2_catalog(w: tauri::State<'_, Worker>, lang: Option<String>) -> Result<Catalog2, String> {
    // The analysis worker keeps its language: its results do not depend on it.
    send(&w.0, |r| Req::V2(Req2::Catalog(lang, r)))
}

/// Oath-generation saves of the save folder, most recent first.
#[tauri::command]
async fn v2_saves() -> Result<Vec<SaveEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| guarded("app", "v2 list saves", || dr_core::v2::planner::list_saves(&default_save_dir()).map_err(err))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn v2_open_save(w: tauri::State<'_, Worker>, path: String) -> Result<CharacterView2, String> {
    send(&w.0, |r| Req::V2(Req2::Open(path, r)))
}

#[tauri::command]
async fn v2_compute(w: tauri::State<'_, Worker>, save: String, build: BuildInput2) -> Result<StatsView2, String> {
    send(&w.0, |r| Req::V2(Req2::Compute(save, build, r)))
}

#[tauri::command]
async fn v2_analyze(w: tauri::State<'_, Worker>, save: String, build: BuildInput2, probes: Vec<Probe2>) -> Result<Vec<Impact2>, String> {
    send(&w.1, |r| Req::V2(Req2::Analyze(save, build, probes, r)))
}

#[tauri::command]
async fn v2_inventory(w: tauri::State<'_, Worker>, save: String) -> Result<Vec<Container2>, String> {
    send(&w.0, |r| Req::V2(Req2::Inventory(save, r)))
}

#[tauri::command]
async fn v2_evaluate_items(w: tauri::State<'_, Worker>, save: String, build: BuildInput2, items: Vec<Candidate2>) -> Result<Vec<Impact2>, String> {
    send(&w.1, |r| Req::V2(Req2::EvaluateItems(save, build, items, r)))
}

/// Build search (stance, oath, points, sigils, tree choices; gear fixed). Long: on the analysis worker.
#[tauri::command]
async fn v2_optimize(w: tauri::State<'_, Worker>, save: String, build: BuildInput2, opts: Option<OptimizeOpts>) -> Result<Optimize2, String> {
    send(&w.1, |r| Req::V2(Req2::Optimize(save, build, opts.unwrap_or_default(), r)))
}

/// Extracts the game data from the installation in use, then reloads both workers on it.
#[tauri::command]
async fn extract(app: tauri::AppHandle, w: tauri::State<'_, Worker>) -> Result<String, String> {
    use tauri::Emitter;
    let run = move || gamesetup::run_extraction(|v| {
        let _ = app.emit("extract-progress", v);
    });
    let root = tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())??;
    send(&w.1, Req::Reload)?;
    send(&w.0, Req::Reload)?;
    Ok(root.display().to_string())
}

/// Frontend errors and notable events go to the same journal.
#[tauri::command]
fn log_event(level: String, source: String, message: String) {
    debuglog::write(&level.to_uppercase(), &format!("ui:{source}"), &message);
}

#[derive(Serialize)]
struct DebugInfo {
    version: String,
    log_path: String,
    data_root: String,
    save_dir: String,
    recent: Vec<String>,
}

#[tauri::command]
fn debug_info() -> DebugInfo {
    DebugInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        log_path: debuglog::path().display().to_string(),
        data_root: gamesetup::data_root().map(|p| p.display().to_string()).unwrap_or_default(),
        save_dir: default_save_dir().display().to_string(),
        recent: debuglog::tail(200),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    debuglog::install_panic_hook("app");
    gamesetup::init_root();
    spawn_session_watch();
    let root = gamesetup::data_root().map(|p| p.display().to_string()).unwrap_or_else(|| "none".into());
    debuglog::info("app", &format!("start v{} ({}), data {root}", env!("CARGO_PKG_VERSION"), if cfg!(debug_assertions) { "debug" } else { "release" }));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        // Debug builds (`tauri dev`) say so in the window title: the release has the same window class, so a window rule
        // of the developer's desktop can tell them apart by the title.
        .setup(|_app| {
            #[cfg(debug_assertions)]
            {
                use tauri::Manager;
                if let Some(w) = _app.get_webview_window("main") {
                    let _ = w.set_title("Dwarven Realms Planner [dev]");
                }
            }
            Ok(())
        })
        .register_uri_scheme_protocol("drassets", |_ctx, request| gamesetup::serve_asset(request))
        .manage(Worker(Mutex::new(spawn_worker("main")), Mutex::new(spawn_worker("analysis"))))
        .invoke_handler(tauri::generate_handler![
            catalog,
            saves,
            open_save,
            compute,
            analyze,
            set_language,
            history_capture,
            history,
            session,
            prefs,
            set_prefs,
            update_mode,
            run_book,
            set_run_note,
            set_farm_level,
            log_event,
            debug_info,
            extract,
            inventory,
            evaluate_items,
            generation,
            v2_catalog,
            v2_saves,
            v2_open_save,
            v2_compute,
            v2_analyze,
            v2_inventory,
            v2_evaluate_items,
            v2_optimize,
            gamesetup::setup_status,
            gamesetup::set_game_dir,
            gamesetup::set_save_dir,
            gamesetup::import_mappings,
            gamesetup::dumper_install,
            gamesetup::dumper_remove,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
