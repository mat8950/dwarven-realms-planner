//! HTTP bridge exposing the Tauri commands, to run the UI in a plain browser:
//! `cargo run --release --bin serve` then `npm run dev` in app/ (Vite proxies /api).

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use dr_core::catalog::Catalog;
use dr_core::debuglog;
use dr_core::gamedata::GameData;
use dr_core::history;
use dr_core::planner::{BuildInput, Planner, default_save_dir, list_saves};
use dr_core::v2::optimize::OptimizeOpts;
use dr_core::v2::planner::{BuildInput2, Candidate2, Probe2};
use dr_core::v2::{Catalog2, GameData2, Planner2};
use serde_json::{Value, json};

/// The v1 catalog and planner; a FORMAT 4 root has none, and the commands that need them fail.
fn v1_data<'a>(v1: &'a mut Option<(Catalog, Planner<'static>)>, root: &std::path::Path) -> Result<&'a mut (Catalog, Planner<'static>)> {
    v1.as_mut().ok_or_else(|| anyhow::anyhow!("{} has no generation 1 data", root.display()))
}

/// Generation 2 (oath build, data FORMAT 4) side of the bridge: `/api/v2/<command>`, loaded on first use.
struct V2 {
    root: PathBuf,
    cache: HashMap<String, &'static GameData2>,
    /// Language, catalog and planner of the loaded data.
    state: Option<(String, Catalog2, Planner2<'static>)>,
    opened: String,
}

impl V2 {
    fn state(&mut self, lang: Option<&str>) -> Result<&mut (String, Catalog2, Planner2<'static>)> {
        let lang = lang.map(str::to_string).or_else(|| self.state.as_ref().map(|s| s.0.clone())).unwrap_or_else(|| "fr".into());
        if self.state.as_ref().is_none_or(|s| s.0 != lang) {
            let gd = match self.cache.get(&lang) {
                Some(gd) => *gd,
                None => {
                    let gd: &'static GameData2 = Box::leak(Box::new(GameData2::load(&self.root, &lang)?));
                    self.cache.insert(lang.clone(), gd);
                    gd
                }
            };
            self.state = Some((lang, Catalog2::build(gd), Planner2::new(gd)));
            self.opened.clear();
        }
        Ok(self.state.as_mut().expect("state set above"))
    }

    /// Opens `save` unless it is the one already loaded.
    fn planner(&mut self, save: &str) -> Result<&mut Planner2<'static>> {
        let reopen = self.opened != save;
        let st = self.state(None)?;
        if reopen {
            st.2.open(save.as_ref())?;
        }
        self.opened = save.to_string();
        Ok(&mut self.state.as_mut().expect("state set above").2)
    }

    fn route(&mut self, cmd: &str, args: &Value) -> Result<Value> {
        let save = args["save"].as_str().unwrap_or("");
        let build = || serde_json::from_value::<BuildInput2>(args["build"].clone());
        Ok(match cmd {
            "catalog" => serde_json::to_value(&self.state(args["lang"].as_str())?.1)?,
            "saves" => serde_json::to_value(dr_core::v2::planner::list_saves(&default_save_dir())?)?,
            "open_save" => {
                let path = args["path"].as_str().unwrap_or("").to_string();
                let v = serde_json::to_value(self.state(None)?.2.open(path.as_ref())?)?;
                self.opened = path;
                v
            }
            "compute" => {
                let b = build()?;
                serde_json::to_value(self.planner(save)?.compute(&b)?)?
            }
            "analyze" => {
                let (b, probes): (_, Vec<Probe2>) = (build()?, serde_json::from_value(args["probes"].clone())?);
                serde_json::to_value(self.planner(save)?.analyze(&b, &probes)?)?
            }
            "inventory" => serde_json::to_value(self.state(None)?.2.inventory(save.as_ref())?)?,
            "evaluate_items" => {
                let (b, items): (_, Vec<Candidate2>) = (build()?, serde_json::from_value(args["items"].clone())?);
                serde_json::to_value(self.planner(save)?.evaluate_items(&b, &items)?)?
            }
            "optimize" => {
                let opts: OptimizeOpts = if args["opts"].is_null() { OptimizeOpts::default() } else { serde_json::from_value(args["opts"].clone())? };
                if let Some(lang) = opts.lang.as_deref() {
                    self.state(Some(lang))?;
                }
                let b = build()?;
                serde_json::to_value(self.planner(save)?.optimize(&b, &opts)?)?
            }
            other => anyhow::bail!("unknown command v2/{other}"),
        })
    }
}

fn main() -> Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    // One game data per language, loaded on first use (the planner borrows it).
    let mut cache: HashMap<String, &'static GameData> = HashMap::new();
    let mut load = |lang: &str| -> Result<(Catalog, Planner<'static>)> {
        let gd = match cache.get(lang) {
            Some(gd) => *gd,
            None => {
                let gd: &'static GameData = Box::leak(Box::new(GameData::load(&root, lang)?));
                cache.insert(lang.to_string(), gd);
                gd
            }
        };
        let catalog = Catalog::build(gd)?;
        let planner = Planner::new(gd, &catalog)?;
        Ok((catalog, planner))
    };
    let mut v1 = if dr_core::v2::is_v2(&root) { None } else { Some(load("fr")?) };
    let mut v2 = V2 { root: std::env::var_os("DR_PLANNER_V2_ROOT").map(PathBuf::from).unwrap_or_else(|| root.clone()), cache: HashMap::new(), state: None, opened: String::new() };
    let mut opened = String::new();
    let mut seen = HashMap::new();
    let addr = std::env::var("DR_PLANNER_ADDR").unwrap_or_else(|_| "127.0.0.1:5174".into());
    let server = tiny_http::Server::http(&addr).map_err(|e| anyhow::anyhow!("{e}"))?;
    eprintln!("dr-planner api on http://{addr}");
    debuglog::install_panic_hook("bridge");
    debuglog::info("bridge", &format!("start on {addr}, data {}", root.display()));
    for mut req in server.incoming_requests() {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let args: Value = serde_json::from_str(&body).unwrap_or(json!({}));
        let cmd = req.url().trim_start_matches("/api/").to_string();
        let res: Result<Value> = (|| {
            if let Some(c) = cmd.strip_prefix("v2/") {
                return v2.route(c, &args);
            }
            // Which side the UI should use: 2 when the v2 root (DR_PLANNER_V2_ROOT, else the data root) is FORMAT 4.
            if cmd == "generation" {
                return Ok(json!(if dr_core::v2::is_v2(&v2.root) { 2 } else { 1 }));
            }
            if cmd == "set_language" {
                v1 = Some(load(args["lang"].as_str().unwrap_or("fr"))?);
                opened.clear();
            }
            Ok(match cmd.as_str() {
                "catalog" => serde_json::to_value(&v1_data(&mut v1, &root)?.0)?,
                "saves" => serde_json::to_value(list_saves(&default_save_dir())?)?,
                "open_save" => {
                    let path = args["path"].as_str().unwrap_or("").to_string();
                    let v = serde_json::to_value(v1_data(&mut v1, &root)?.1.open(path.as_ref())?)?;
                    opened = path;
                    v
                }
                "analyze" => {
                    let planner = &mut v1_data(&mut v1, &root)?.1;
                    let save = args["save"].as_str().unwrap_or("").to_string();
                    if save != opened {
                        planner.open(save.as_ref())?;
                        opened = save;
                    }
                    let probes: Vec<dr_core::planner::Probe> = serde_json::from_value(args["probes"].clone())?;
                    serde_json::to_value(planner.analyze(&serde_json::from_value::<BuildInput>(args["build"].clone())?, &probes)?)?
                }
                "inventory" => serde_json::to_value(v1_data(&mut v1, &root)?.1.inventory(args["save"].as_str().unwrap_or("").as_ref())?)?,
                "evaluate_items" => {
                    let planner = &mut v1_data(&mut v1, &root)?.1;
                    let save = args["save"].as_str().unwrap_or("").to_string();
                    if save != opened {
                        planner.open(save.as_ref())?;
                        opened = save;
                    }
                    let items: Vec<dr_core::planner::Candidate> = serde_json::from_value(args["items"].clone())?;
                    serde_json::to_value(planner.evaluate_items(&serde_json::from_value::<BuildInput>(args["build"].clone())?, &items)?)?
                }
                "set_language" => serde_json::to_value(&v1_data(&mut v1, &root)?.0)?,
                "history_capture" => {
                    let planner = &mut v1_data(&mut v1, &root)?.1;
                    let mut added = Vec::new();
                    for s in list_saves(&default_save_dir())? {
                        let path = PathBuf::from(&s.path);
                        let key = history::save_key(&path);
                        if history::capture(planner, &path, &key, &mut seen)? {
                            added.push(key);
                        }
                    }
                    opened.clear();
                    serde_json::to_value(added)?
                }
                "history" => serde_json::to_value(history::load(&history::save_key(args["save"].as_str().unwrap_or("").as_ref()))?)?,
                "session" => {
                    let save = std::path::PathBuf::from(args["save"].as_str().unwrap_or(""));
                    dr_core::session::record(&save)?;
                    serde_json::to_value(dr_core::session::load(&history::save_key(&save)))?
                }
                "prefs" => serde_json::to_value(dr_core::setup::prefs())?,
                "set_prefs" => {
                    dr_core::setup::set_prefs(serde_json::from_value(args["prefs"].clone())?)?;
                    serde_json::Value::Null
                }
                "run_book" => serde_json::to_value(dr_core::session::book(&history::save_key(args["save"].as_str().unwrap_or("").as_ref())))?,
                "set_run_note" => {
                    let key = history::save_key(args["save"].as_str().unwrap_or("").as_ref());
                    let note = serde_json::from_value(args["note"].clone())?;
                    serde_json::to_value(dr_core::session::set_note(&key, args["id"].as_str().unwrap_or(""), note)?)?
                }
                "set_farm_level" => {
                    let key = history::save_key(args["save"].as_str().unwrap_or("").as_ref());
                    serde_json::to_value(dr_core::session::set_level(&key, args["since"].as_f64().unwrap_or(0.0), args["level"].as_i64().unwrap_or(0))?)?
                }
                "compute" => serde_json::to_value(v1_data(&mut v1, &root)?.1.compute(&serde_json::from_value::<BuildInput>(args["build"].clone())?)?)?,
                "log_event" => {
                    let a = |k: &str| args[k].as_str().unwrap_or("").to_string();
                    debuglog::write(&a("level").to_uppercase(), &format!("ui:{}", a("source")), &a("message"));
                    json!(null)
                }
                "debug_info" => json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "log_path": debuglog::path().display().to_string(),
                    "data_root": root.display().to_string(),
                    "save_dir": default_save_dir().display().to_string(),
                    "recent": debuglog::tail(200),
                }),
                other => anyhow::bail!("unknown command {other}"),
            })
        })();
        let (code, out) = match res {
            Ok(v) => (200, v.to_string()),
            Err(e) => {
                debuglog::error("bridge", &format!("{cmd} failed: {e:#}"));
                (500, json!(format!("{e:#}")).to_string())
            }
        };
        let header = tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap();
        let _ = req.respond(tiny_http::Response::from_string(out).with_status_code(code).with_header(header));
    }
    Ok(())
}
