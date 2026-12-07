//! Build search: from the opened character and a build, the stance, oath, oath points, sigil and modifier picks
//! and main tree choices that deal the most damage, gear fixed. Every candidate is measured with the same engine
//! as `compute`; the search is greedy (one oath point, one choice at a time) and capped in evaluations.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::assumptions as A;
use super::catalog::{stance_name, tag_name};
use super::data::{GameData2, OathNodeRow, OathRow};
use super::dps::{Dps2, OathView};
use super::planner::{BuildInput2, ItemEdit, MAIN_TREE, Planner2, Probe2};
use super::save::OathState;
use super::stats::STANCE_TAGS;

/// What the search maximises: the `dps` or `dps_boss` total, as in `Impact2`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Objective2 {
    #[default]
    Dps,
    DpsBoss,
}

/// Options of a search; every part can be switched off.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct OptimizeOpts {
    pub objective: Objective2,
    /// Other stances (with a weapon the character owns) and every oath of each.
    pub oaths: bool,
    /// Place the oath points again. Off: the current oath keeps the save's ranks (other oaths are still filled).
    pub oath_points: bool,
    /// Sigil and modifier picks of the oath's choice nodes.
    pub sigils: bool,
    /// Main tree choice nodes.
    pub tree: bool,
    /// Gain of one typical roll of each stat ("next stat to chase").
    pub stat_priorities: bool,
    /// Oath points to place; `None`: the points spent in the save's current oath.
    pub oath_budget: Option<i64>,
    pub top_n: usize,
    /// Evaluation cap: the search stops there and says so.
    pub max_evaluations: usize,
    /// Language of the names (the bridge loads it; the search itself ignores it).
    pub lang: Option<String>,
}

impl Default for OptimizeOpts {
    fn default() -> Self {
        OptimizeOpts { objective: Objective2::Dps, oaths: true, oath_points: true, sigils: true, tree: true, stat_priorities: true, oath_budget: None, top_n: 10, max_evaluations: 40_000, lang: None }
    }
}

/// One attack of a rotation: how often it is used and what it deals.
#[derive(Serialize, Clone, Debug)]
pub struct RotationLine2 {
    pub attack: String,
    /// `primary`, `secondary` or `basic`.
    pub slot: String,
    pub casts_per_sec: f64,
    /// Share of the time spent in it, in %.
    pub time_share_pct: f64,
    pub dps: f64,
    pub dps_boss: f64,
}

/// One damage source of a build.
#[derive(Serialize, Clone, Debug)]
pub struct DpsLine2 {
    pub source: String,
    /// `attack`, `basic` or `sigil`.
    pub kind: String,
    pub dps: f64,
    pub dps_boss: f64,
    /// Share of the objective's total, in %.
    pub share_pct: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct OptResult2 {
    pub label: String,
    pub stance: u8,
    pub stance_name: String,
    pub weapon: String,
    pub oath: String,
    pub oath_name: String,
    pub primary_sigil: Option<String>,
    pub secondary_sigil: Option<String>,
    /// Objective value and its change over the current build, in %.
    pub value: f64,
    pub delta_pct: f64,
    /// The build to send to `compute` to see it as a what-if.
    pub build: BuildInput2,
    /// What to change, in game names.
    pub changes: Vec<String>,
    /// Where the damage comes from compared with the current build.
    pub why: Vec<String>,
    pub rotation: Vec<RotationLine2>,
    pub dps_split: Vec<DpsLine2>,
    /// Open assumptions the result leans on.
    pub notes: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StatPriority2 {
    pub tag: String,
    pub name: String,
    /// The probed roll (DT_Base_Item_Attributes value at item level 80, as the UI's probes).
    pub delta: f64,
    pub gain_pct: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Optimize2 {
    pub objective: Objective2,
    pub baseline_value: f64,
    pub baseline: OptResult2,
    pub results: Vec<OptResult2>,
    pub stat_priorities: Vec<StatPriority2>,
    pub assumptions: Vec<String>,
    pub evaluated: usize,
    /// The evaluation cap stopped the search before its end.
    pub truncated: bool,
    pub elapsed_ms: f64,
}

/// Typical roll of a stat for the priorities: the UI's probe (value + per level x item level 80).
const PROBE_ITEM_LEVEL: f64 = 80.0;
/// Candidates that get the main tree pass (the most expensive part).
const TREE_PASS_CANDIDATES: usize = 4;
/// Coordinate passes over choice nodes before giving up on stability.
const MAX_PASSES: usize = 3;

struct Search<'p, 'g> {
    p: &'p Planner2<'g>,
    objective: Objective2,
    evaluated: usize,
    cap: usize,
}

impl Search<'_, '_> {
    fn dps(&mut self, b: &BuildInput2) -> Option<Dps2> {
        self.evaluated += 1;
        self.p.quick_dps(b).ok()
    }

    fn value(&mut self, b: &BuildInput2) -> f64 {
        let o = self.objective;
        self.dps(b).map(|d| pick(o, &d)).unwrap_or(f64::NEG_INFINITY)
    }

    fn exhausted(&self) -> bool {
        self.evaluated >= self.cap
    }

    /// Measure of an oath state in the build `base` at `stance`, until the cap.
    fn oath_value(&mut self, base: &BuildInput2, stance: u8, st: &OathState) -> Option<f64> {
        (!self.exhausted()).then(|| self.value(&with_oath(base, stance, st)))
    }
}

fn pick(o: Objective2, d: &Dps2) -> f64 {
    match o {
        Objective2::Dps => d.total,
        Objective2::DpsBoss => d.total_boss,
    }
}

/// Ranks of every node under its table id (the save writes `Q`, `Edge`...).
fn normalized(tree: &OathRow, st: &OathState) -> OathState {
    let view = OathView { tree, state: st };
    OathState {
        subclass: st.subclass.clone(),
        ranks: tree.nodes.iter().map(|n| (n.id.clone(), view.rank(&n.id))).filter(|(_, r)| *r > 0).collect(),
        choices: tree.nodes.iter().filter_map(|n| view.choice(&n.id).map(|c| (n.id.clone(), c.to_string()))).collect(),
    }
}

fn spent(tree: &OathRow, st: &OathState) -> i64 {
    tree.nodes.iter().filter(|n| !n.free).map(|n| st.ranks.get(&n.id).copied().unwrap_or(0)).sum()
}

/// A new oath: free nodes learned, single-option attacks chosen.
fn fresh(tree: &OathRow) -> OathState {
    let mut st = OathState { subclass: tree.id.clone(), ..Default::default() };
    for n in tree.nodes.iter().filter(|n| n.free) {
        st.ranks.insert(n.id.clone(), 1);
        if let [only] = n.attack_options.as_slice() {
            st.choices.insert(n.id.clone(), only.clone());
        }
    }
    st
}

/// Options of a choice node: an attack, a sigil, or a modifier of the sigil chosen on its line.
fn options(gd: &GameData2, tree: &OathRow, st: &OathState, n: &OathNodeRow) -> Vec<String> {
    match n.kind.as_str() {
        "Attack" => n.attack_options.clone(),
        "Sigil" => n.sigil_options.clone(),
        "Modifier" => {
            tree.nodes.iter().find(|s| s.kind == "Sigil" && s.slot == n.slot).and_then(|s| st.choices.get(&s.id)).and_then(|id| gd.sigil(id)).map(|s| s.modifiers.clone()).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Picks a sigil, and keeps the line's modifier pick valid for it.
fn choose(gd: &GameData2, tree: &OathRow, st: &mut OathState, n: &OathNodeRow, option: &str) {
    st.choices.insert(n.id.clone(), option.to_string());
    if n.kind == "Sigil"
        && let Some(m) = tree.nodes.iter().find(|m| m.kind == "Modifier" && m.slot == n.slot)
        && st.choices.contains_key(&m.id)
    {
        let mods = options(gd, tree, st, m);
        if !st.choices.get(&m.id).is_some_and(|c| mods.contains(c)) {
            match mods.first() {
                Some(first) => st.choices.insert(m.id.clone(), first.clone()),
                None => st.choices.remove(&m.id),
            };
        }
    }
}

fn with_oath(base: &BuildInput2, stance: u8, st: &OathState) -> BuildInput2 {
    let mut b = base.clone();
    b.stance = Some(stance);
    b.oaths.insert(stance, st.clone());
    b
}

/// Places `budget` oath points one at a time where they add the most, within row thresholds and requirements;
/// a choice node tries each of its options when it is learned. `value` measures an oath state (`None`: the
/// evaluation cap is reached).
fn allocate(gd: &GameData2, tree: &OathRow, budget: i64, value: &mut dyn FnMut(&OathState) -> Option<f64>) -> OathState {
    let mut st = fresh(tree);
    while spent(tree, &st) < budget {
        let Some(cur) = value(&st) else { break };
        let points = spent(tree, &st);
        let mut best: Option<(f64, OathState)> = None;
        for n in &tree.nodes {
            let rank = st.ranks.get(&n.id).copied().unwrap_or(0);
            let view = OathView { tree, state: &st };
            let required = n.requires.as_deref().is_none_or(|r| tree.nodes.iter().find(|x| x.id.eq_ignore_ascii_case(r)).is_some_and(|x| view.learned(x)));
            if n.free || rank >= n.ranks || points < n.row_points || !required {
                continue;
            }
            let mut next = st.clone();
            next.ranks.insert(n.id.clone(), rank + 1);
            let opts = if rank == 0 { options(gd, tree, &next, n) } else { Vec::new() };
            let variants: Vec<OathState> = if opts.is_empty() {
                vec![next]
            } else {
                opts.iter()
                    .map(|o| {
                        let mut v = next.clone();
                        choose(gd, tree, &mut v, n, o);
                        v
                    })
                    .collect()
            };
            for v in variants {
                let Some(val) = value(&v) else { return best.map(|(_, b)| b).unwrap_or(st) };
                if best.as_ref().is_none_or(|(g, _)| val - cur > *g + 1e-9) {
                    best = Some((val - cur, v));
                }
            }
        }
        match best {
            Some((_, next)) => st = next,
            None => break,
        }
    }
    st
}

/// Each learned choice node takes its best option, the others fixed, until nothing improves.
fn choice_pass(gd: &GameData2, tree: &OathRow, mut st: OathState, value: &mut dyn FnMut(&OathState) -> Option<f64>) -> OathState {
    let Some(mut best) = value(&st) else { return st };
    for _ in 0..MAX_PASSES {
        let mut improved = false;
        for n in tree.nodes.iter().filter(|n| matches!(n.kind.as_str(), "Sigil" | "Modifier" | "Attack")) {
            if st.ranks.get(&n.id).copied().unwrap_or(0) <= 0 && !n.free {
                continue;
            }
            for o in options(gd, tree, &st, n) {
                if st.choices.get(&n.id) == Some(&o) {
                    continue;
                }
                let mut v = st.clone();
                choose(gd, tree, &mut v, n, &o);
                let Some(val) = value(&v) else { return st };
                if val > best + 1e-9 {
                    (best, st, improved) = (val, v, true);
                }
            }
        }
        if !improved {
            break;
        }
    }
    st
}

/// Main tree choice nodes: the owned option of each swapped for the best one, until nothing improves.
fn tree_pass(s: &mut Search, gd: &GameData2, mut b: BuildInput2) -> BuildInput2 {
    let mut owned: BTreeSet<String> = b.tree.clone().unwrap_or_default().into_iter().collect();
    let mut best = s.value(&b);
    for _ in 0..MAX_PASSES {
        let mut improved = false;
        for n in gd.tree.nodes.iter().filter(|n| n.kind == "Choice" && n.options.len() > 1) {
            let held: Vec<&String> = n.options.iter().filter(|o| owned.contains(*o)).collect();
            let [cur] = held.as_slice() else { continue };
            let cur = (*cur).clone();
            for o in n.options.iter().filter(|o| **o != cur) {
                if s.exhausted() {
                    break;
                }
                let mut rows = owned.clone();
                rows.remove(&cur);
                rows.insert(o.clone());
                let mut trial = b.clone();
                trial.tree = Some(rows.iter().cloned().collect());
                let val = s.value(&trial);
                if val > best + 1e-9 {
                    (best, owned, b, improved) = (val, rows, trial, true);
                    break;
                }
            }
        }
        if !improved {
            break;
        }
    }
    b
}

/// A weapon the character owns: its row, name, stance and lines.
struct Weapon {
    row: String,
    name: String,
    stance: u8,
    edit: Option<ItemEdit>,
}

struct Candidate {
    label: String,
    build: BuildInput2,
    weapon: String,
    value: f64,
}

impl<'g> Planner2<'g> {
    /// The builds that deal the most damage for `opts.objective`, from the build `b` of the opened character.
    pub fn optimize(&mut self, b: &BuildInput2, opts: &OptimizeOpts) -> Result<Optimize2> {
        let t0 = Instant::now();
        let gd = self.game;
        let ch = self.loaded()?.clone();
        // The base build spells out the tree, so the tree pass can swap rows.
        let mut base = b.clone();
        if base.tree.is_none() {
            base.tree = Some(ch.skills.iter().filter(|s| s.table == MAIN_TREE).map(|s| s.row.clone()).collect());
            base.tree_ranks.get_or_insert_with(BTreeMap::new).extend(ch.skills.iter().filter(|s| s.table == MAIN_TREE && s.level > 1).map(|s| (s.row.clone(), s.level)));
        }
        let weapon_row = base.weapon_row.clone().or_else(|| ch.hotbar.first().cloned().flatten().map(|w| w.row));
        let cur_stance = base.stance.or_else(|| weapon_row.as_deref().and_then(|r| gd.items.get(r)).and_then(|r| r.stance)).or_else(|| ch.oaths.keys().next().copied()).unwrap_or(0);
        let cur_oath = base.oaths.get(&cur_stance).or_else(|| ch.oaths.get(&cur_stance)).cloned();
        let cur_tree = cur_oath.as_ref().and_then(|o| gd.oath(&o.subclass));
        let budget = opts.oath_budget.unwrap_or_else(|| cur_oath.as_ref().zip(cur_tree).map(|(o, t)| spent(t, &normalized(t, o))).unwrap_or(0));
        let weapon_name = |row: &str| gd.items.get(row).map(|i| i.name.clone()).unwrap_or_else(|| row.to_string());
        let cur_weapon = weapon_row.as_deref().map(weapon_name).unwrap_or_default();

        let mut s = Search { p: self, objective: opts.objective, evaluated: 0, cap: opts.max_evaluations.max(1) };
        let baseline_value = s.value(&base);
        let mut cands: Vec<Candidate> = Vec::new();

        // (a) Stances with an owned weapon: the hotbar, the bag and the stashes; per stance, the weapon that does
        // the most with the build as it is.
        let mut stances: BTreeMap<u8, (f64, Weapon)> = BTreeMap::new();
        stances.insert(cur_stance, (baseline_value, Weapon { row: weapon_row.clone().unwrap_or_default(), name: cur_weapon.clone(), stance: cur_stance, edit: None }));
        if opts.oaths {
            let mut owned: Vec<Weapon> = Vec::new();
            for it in ch.hotbar.iter().skip(1).flatten() {
                if let Some(st) = gd.items.get(&it.row).and_then(|r| r.stance) {
                    let v = s.p.item_view(it, None);
                    owned.push(Weapon { row: it.row.clone(), name: v.name.clone(), stance: st, edit: Some(ItemEdit { attributes: v.attributes, sockets: None, monogram: Some(v.monogram) }) });
                }
            }
            for c in s.p.inventory(&ch.path).unwrap_or_default() {
                for it in c.items.into_iter().filter(|i| i.weapon) {
                    let Some(st) = it.stance else { continue };
                    owned.push(Weapon {
                        row: it.item.row.clone(),
                        name: it.item.name.clone(),
                        stance: st,
                        edit: Some(ItemEdit { attributes: it.item.attributes, sockets: None, monogram: Some(it.item.monogram) }),
                    });
                }
            }
            for w in owned.into_iter().filter(|w| w.stance != cur_stance && gd.oaths.iter().any(|o| o.stance == w.stance)) {
                let mut trial = base.clone();
                trial.stance = Some(w.stance);
                trial.weapon_row = Some(w.row.clone());
                trial.weapon = w.edit.clone();
                let v = s.value(&trial);
                if stances.get(&w.stance).is_none_or(|(best, _)| v > *best) {
                    stances.insert(w.stance, (v, w));
                }
            }
        }

        for (stance, (_, w)) in &stances {
            let mut sb = base.clone();
            if *stance != cur_stance {
                sb.stance = Some(*stance);
                sb.weapon_row = Some(w.row.clone());
                sb.weapon = w.edit.clone();
            }
            let trees: Vec<&OathRow> = if opts.oaths { gd.oaths.iter().filter(|o| o.stance == *stance).collect() } else { cur_tree.into_iter().collect() };
            for tree in trees {
                let current = *stance == cur_stance && cur_oath.as_ref().is_some_and(|o| o.subclass == tree.id);
                let oath_name = &tree.name;
                if current {
                    let kept = normalized(tree, cur_oath.as_ref().expect("current oath"));
                    if opts.sigils {
                        let st = choice_pass(gd, tree, kept.clone(), &mut |st| s.oath_value(&sb, *stance, st));
                        if st != kept {
                            let b = with_oath(&sb, *stance, &st);
                            cands.push(Candidate { label: format!("{oath_name}: your points, best picks"), value: s.value(&b), build: b, weapon: w.name.clone() });
                        }
                    }
                }
                if !current || opts.oath_points {
                    let mut st = allocate(gd, tree, budget, &mut |st| s.oath_value(&sb, *stance, st));
                    if opts.sigils {
                        st = choice_pass(gd, tree, st, &mut |st| s.oath_value(&sb, *stance, st));
                    }
                    let b = with_oath(&sb, *stance, &st);
                    let label = if current { format!("{oath_name}: points placed again") } else { format!("{oath_name} ({})", stance_label(gd, *stance)) };
                    cands.push(Candidate { label, value: s.value(&b), build: b, weapon: w.name.clone() });
                }
                if s.exhausted() {
                    break;
                }
            }
        }

        // (d) Main tree choices on the best candidates and on the build as it is.
        if opts.tree {
            cands.sort_by(|a, b| b.value.total_cmp(&a.value));
            let mut tuned: Vec<Candidate> = Vec::new();
            let tops: Vec<(String, BuildInput2, String)> = std::iter::once(("Main tree choices".to_string(), base.clone(), cur_weapon.clone()))
                .chain(cands.iter().take(TREE_PASS_CANDIDATES).map(|c| (format!("{} + tree choices", c.label), c.build.clone(), c.weapon.clone())))
                .collect();
            for (label, b, weapon) in tops {
                if s.exhausted() {
                    break;
                }
                let t = tree_pass(&mut s, gd, b.clone());
                if t.tree != b.tree {
                    tuned.push(Candidate { label, value: s.value(&t), build: t, weapon });
                }
            }
            cands.extend(tuned);
        }

        // Best first, one per distinct build, better than the current build.
        cands.sort_by(|a, b| b.value.total_cmp(&a.value));
        let mut seen = BTreeSet::new();
        cands.retain(|c| c.value > baseline_value * (1.0 + 1e-6) && seen.insert(serde_json::to_string(&c.build).unwrap_or_default()));
        cands.truncate(opts.top_n.max(1));

        let evaluated_search = s.evaluated;
        let truncated = s.exhausted();
        let base_dps = s.dps(&base).unwrap_or_default();
        let ctx = Describe { gd, objective: opts.objective, base: &base, base_dps: &base_dps, baseline_value, cur_stance, cur_weapon: &cur_weapon, ch_oaths: &ch.oaths };
        let baseline = ctx.result("Current build", &base, &base_dps, &cur_weapon);
        let mut results = Vec::with_capacity(cands.len());
        for c in &cands {
            let d = s.dps(&c.build).unwrap_or_default();
            results.push(ctx.result(&c.label, &c.build, &d, &c.weapon));
        }

        let stat_priorities = if opts.stat_priorities { self.stat_priorities(&base, opts.objective)? } else { Vec::new() };
        let mut assumptions = vec![
            match opts.oath_budget {
                None => format!("Oath point budget: {budget} (the points spent in the current oath)"),
                Some(b) if b >= 100 => "Oath point budget: the full tree (every node that adds damage gets its points)".into(),
                Some(b) => format!("Oath point budget: {b}"),
            },
            "Oath points are placed one at a time where they add the most damage (row thresholds and requirements kept); choice nodes try each option".into(),
            "Gear fixed; another stance needs a weapon you own (hotbar, bag or stash): the one that deals the most with the build as it is".into(),
            "Main tree: each choice node takes its best option, the others fixed, until nothing improves; other nodes unchanged".into(),
        ];
        if truncated {
            assumptions.push(format!("The search stopped at {} evaluations: other options were not tried", opts.max_evaluations));
        }
        assumptions.extend(A::base_lines(gd));
        Ok(Optimize2 {
            objective: opts.objective,
            baseline_value,
            baseline,
            results,
            stat_priorities,
            assumptions,
            evaluated: evaluated_search,
            truncated,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Gain of one typical roll of each rollable stat, best first (gear fixed).
    fn stat_priorities(&mut self, b: &BuildInput2, objective: Objective2) -> Result<Vec<StatPriority2>> {
        let gd = self.game;
        let mut rolls: BTreeMap<String, f64> = BTreeMap::new();
        for a in gd.affixes.iter().filter(|a| a.rollable && !a.tag.starts_with("EasyRPG.Items.Modifiers.")) {
            let v = a.value + a.per_level * PROBE_ITEM_LEVEL;
            let e = rolls.entry(a.tag.clone()).or_insert(0.0);
            *e = e.max(v);
        }
        rolls.retain(|_, v| *v > 0.0);
        let probes: Vec<Probe2> = rolls.iter().map(|(t, v)| Probe2::Plain(t.clone(), *v)).collect();
        let impacts = self.analyze(b, &probes)?;
        let mut out: Vec<StatPriority2> = impacts
            .into_iter()
            .map(|i| {
                let gain = match objective {
                    Objective2::Dps => i.dps,
                    Objective2::DpsBoss => i.dps_boss,
                };
                StatPriority2 { name: attr_name(gd, &i.tag), tag: i.tag, delta: i.delta, gain_pct: gain * 100.0 }
            })
            .filter(|p| p.gain_pct > 1e-6)
            .collect();
        out.sort_by(|a, b| b.gain_pct.total_cmp(&a.gain_pct));
        Ok(out)
    }
}

/// Whether the engine counts a notable or capstone: only the hooks that spawn attacks on a cast are modelled
/// (`dps::hook_damage`). Other node kinds are counted through their tags.
fn counted(gd: &GameData2, tree: &OathRow, n: &OathNodeRow) -> bool {
    !matches!(n.kind.as_str(), "Notable" | "Capstone")
        || gd.hooks.get(&format!("{}.{}", tree.id, n.id)).is_some_and(|h| h.iter().any(|e| e.verb == "SpawnAttack" && matches!(e.trigger.as_str(), "CastStarted" | "CastStrike" | "CastHit")))
}

fn attr_name(gd: &GameData2, tag: &str) -> String {
    gd.attribute(tag).map(|a| a.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| tag_name(gd, tag))
}

fn stance_label(gd: &GameData2, stance: u8) -> String {
    let key = STANCE_TAGS.iter().find(|s| s.stance == stance).map(|s| s.key).unwrap_or("?");
    stance_name(gd, stance, key)
}

/// Turns a build into a result: what changed from the current build, its rotation and damage split.
struct Describe<'a> {
    gd: &'a GameData2,
    objective: Objective2,
    base: &'a BuildInput2,
    base_dps: &'a Dps2,
    baseline_value: f64,
    cur_stance: u8,
    cur_weapon: &'a str,
    ch_oaths: &'a BTreeMap<u8, OathState>,
}

impl Describe<'_> {
    fn oath_of(&self, b: &BuildInput2, stance: u8) -> Option<(&OathRow, OathState)> {
        let st = b.oaths.get(&stance).or_else(|| self.ch_oaths.get(&stance))?;
        let tree = self.gd.oath(&st.subclass)?;
        Some((tree, normalized(tree, st)))
    }

    fn sigil(&self, tree: &OathRow, st: &OathState, slot: &str) -> Option<String> {
        OathView { tree, state: st }.pick("Sigil", slot).and_then(|id| self.gd.sigil(&id)).map(|s| s.name.clone())
    }

    fn result(&self, label: &str, b: &BuildInput2, d: &Dps2, weapon: &str) -> OptResult2 {
        let gd = self.gd;
        let stance = b.stance.unwrap_or(self.cur_stance);
        let oath = self.oath_of(b, stance);
        let old = self.oath_of(self.base, self.cur_stance);
        let value = pick(self.objective, d);
        let mut changes = Vec::new();
        if stance != self.cur_stance {
            changes.push(format!("Stance: {} -> {}", stance_label(gd, self.cur_stance), stance_label(gd, stance)));
        }
        if weapon != self.cur_weapon {
            changes.push(format!("Weapon: {} -> {weapon}", self.cur_weapon));
        }
        let mut notes = Vec::new();
        if let Some((tree, st)) = &oath {
            let same = old.as_ref().is_some_and(|(t, _)| t.id == tree.id);
            if !same {
                changes.push(format!("Oath: {} -> {}", old.as_ref().map(|(t, _)| t.name.as_str()).unwrap_or("none"), tree.name));
            }
            let empty = OathState::default();
            let prev = old.as_ref().filter(|_| same).map(|(_, s)| s).unwrap_or(&empty);
            let mut points = Vec::new();
            for n in tree.nodes.iter().filter(|n| !n.free) {
                let (a, z) = (prev.ranks.get(&n.id).copied().unwrap_or(0), st.ranks.get(&n.id).copied().unwrap_or(0));
                if a != z {
                    points.push(if same { format!("{} {a} -> {z}", n.name) } else { format!("{} {z}", n.name) });
                }
            }
            if !points.is_empty() {
                changes.push(format!("Oath points: {}", points.join(", ")));
            }
            for n in tree.nodes.iter().filter(|n| matches!(n.kind.as_str(), "Sigil" | "Modifier")) {
                // Another oath: its pick is compared with the old oath's pick of the same line.
                let a = if same { prev.choices.get(&n.id) } else { old.as_ref().and_then(|(t, s)| t.nodes.iter().find(|m| m.kind == n.kind && m.slot == n.slot).and_then(|m| s.choices.get(&m.id))) };
                let z = st.choices.get(&n.id);
                if a != z && z.is_some() {
                    let name = |c: Option<&String>| match (n.kind.as_str(), c) {
                        (_, None) => "none".to_string(),
                        ("Sigil", Some(id)) => gd.sigil(id).map(|s| s.name.clone()).unwrap_or_else(|| id.clone()),
                        (_, Some(tag)) => attr_name(gd, tag),
                    };
                    changes.push(format!("{} {}: {} -> {}", n.slot, n.kind.to_lowercase(), name(a), name(z)));
                }
            }
            // Oath nodes with ranks whose effect the engine does not count: their points add nothing here.
            let uncounted: Vec<&str> = tree.nodes.iter().filter(|n| !counted(gd, tree, n) && st.ranks.get(&n.id).copied().unwrap_or(0) > 0).map(|n| n.name.as_str()).collect();
            if !uncounted.is_empty() {
                notes.push(format!("Not counted: {} (their effects are in the combat code)", uncounted.join(", ")));
            }
            let dropped: Vec<&str> = tree
                .nodes
                .iter()
                .filter(|n| !counted(gd, tree, n))
                .filter(|n| same && prev.ranks.get(&n.id).copied().unwrap_or(0) > st.ranks.get(&n.id).copied().unwrap_or(0))
                .map(|n| n.name.as_str())
                .collect();
            if !dropped.is_empty() {
                notes.push(format!("Points taken from {}: their effects are not counted, so their loss does not show", dropped.join(", ")));
            }
        }
        let old_rows: BTreeSet<&String> = self.base.tree.iter().flatten().collect();
        let new_rows: BTreeSet<&String> = b.tree.iter().flatten().collect();
        let skill_name = |r: &str| gd.skill(MAIN_TREE, r).map(|s| if s.name.is_empty() { s.title.clone() } else { s.name.clone() }).unwrap_or_else(|| r.to_string());
        for n in gd.tree.nodes.iter().filter(|n| n.kind == "Choice") {
            let was = n.options.iter().find(|o| old_rows.contains(o));
            let now = n.options.iter().find(|o| new_rows.contains(o));
            if let (Some(a), Some(z)) = (was, now)
                && a != z
            {
                changes.push(format!("Tree: {} -> {}", skill_name(a), skill_name(z)));
            }
        }

        let boss = self.objective == Objective2::DpsBoss;
        let share = |dps: f64, dps_boss: f64| if value > 0.0 { 100.0 * if boss { dps_boss } else { dps } / value } else { 0.0 };
        let mut rotation: Vec<RotationLine2> = d
            .attacks
            .iter()
            .chain([&d.basic])
            .map(|a| RotationLine2 {
                attack: a.name.clone(),
                slot: a.slot.clone(),
                casts_per_sec: a.casts_per_sec,
                time_share_pct: 100.0 * a.casts_per_sec * a.cast_time,
                dps: a.dps,
                dps_boss: a.dps_boss,
            })
            .collect();
        rotation.sort_by(|a, b| b.time_share_pct.total_cmp(&a.time_share_pct));
        let lines = |d: &Dps2| -> Vec<DpsLine2> {
            d.attacks
                .iter()
                .map(|a| (a.name.clone(), "attack", a.dps, a.dps_boss))
                .chain([(d.basic.name.clone(), "basic", d.basic.dps, d.basic.dps_boss)])
                .chain(d.sigils.iter().map(|g| (g.name.clone(), "sigil", g.dps, g.dps_boss)))
                .map(|(source, kind, dps, dps_boss)| DpsLine2 { share_pct: share(dps, dps_boss), source, kind: kind.into(), dps, dps_boss })
                .collect()
        };
        let dps_split = lines(d);
        let pick_line = |l: &DpsLine2| if boss { l.dps_boss } else { l.dps };
        let mut why = Vec::new();
        let before = lines(self.base_dps);
        for l in &dps_split {
            let was = before.iter().find(|x| x.source == l.source).map(pick_line).unwrap_or(0.0);
            if (pick_line(l) - was).abs() >= 0.01 * self.baseline_value.max(1.0) {
                why.push(format!("{}: {:.0} -> {:.0} dps", l.source, was, pick_line(l)));
            }
        }
        for l in before.iter().filter(|x| !dps_split.iter().any(|n| n.source == x.source) && pick_line(x) > 0.0) {
            why.push(format!("{}: {:.0} -> 0 dps", l.source, pick_line(l)));
        }
        let busy = |d: &Dps2| 100.0 * d.attack_time_share;
        if (busy(d) - busy(self.base_dps)).abs() >= 1.0 {
            why.push(format!("Time in weapon attacks: {:.0} % -> {:.0} %", busy(self.base_dps), busy(d)));
        }
        let sigil_share: f64 = dps_split.iter().filter(|l| l.kind == "sigil").map(|l| l.share_pct).sum();
        for g in d.sigils.iter().filter(|g| g.fires_per_sec > 0.0) {
            let cross = if g.fires_cross_per_sec > 0.0 { format!(", {:.2} on the other attack", g.fires_cross_per_sec) } else { String::new() };
            notes.push(format!(
                "{}: {:.2} fires/s on its linked attack, {:.2} on basic swings{cross} ({} charges a fire){}",
                g.name,
                g.fires_linked_per_sec,
                g.fires_basic_per_sec,
                g.charges_needed,
                if g.ceiling_per_sec.is_some_and(|c| g.fires_per_sec >= c - 1e-9) { ", at its fire ceiling" } else { "" }
            ));
        }
        if sigil_share > 50.0 {
            notes.push(format!("{sigil_share:.0} % of this damage is sigil fires (a fire's trigger bonus and stored bars are not traced)"));
        }
        let (tree, st) = oath.map(|(t, s)| (Some(t), s)).unwrap_or((None, OathState::default()));
        OptResult2 {
            label: label.to_string(),
            stance,
            stance_name: stance_label(gd, stance),
            weapon: weapon.to_string(),
            oath: tree.map(|t| t.id.clone()).unwrap_or_default(),
            oath_name: tree.map(|t| t.name.clone()).unwrap_or_default(),
            primary_sigil: tree.and_then(|t| self.sigil(t, &st, "Primary")),
            secondary_sigil: tree.and_then(|t| self.sigil(t, &st, "Secondary")),
            value,
            delta_pct: if self.baseline_value > 0.0 { 100.0 * (value / self.baseline_value - 1.0) } else { 0.0 },
            build: b.clone(),
            changes,
            why,
            rotation,
            dps_split,
            notes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2::data::OathNodeRow;

    fn node(id: &str, kind: &str, row_points: i64, ranks: i64, requires: Option<&str>, sigils: &[&str]) -> OathNodeRow {
        OathNodeRow { id: id.into(), kind: kind.into(), row_points, ranks, requires: requires.map(str::to_string), sigil_options: sigils.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    /// A toy tree: `low` (1 a rank) is open, `high` (10) opens at 3 points spent, `sig` needs `high` and is worth
    /// 5 with option Y, 1 with X.
    fn toy() -> OathRow {
        let mut q = node("q", "Attack", 0, 1, None, &[]);
        q.free = true;
        OathRow {
            id: "toy".into(),
            nodes: vec![q, node("low", "Stat", 0, 3, None, &[]), node("high", "Stat", 3, 1, None, &[]), node("sig", "Sigil", 0, 1, Some("high"), &["X", "Y"])],
            ..Default::default()
        }
    }

    fn toy_value(st: &OathState) -> f64 {
        let r = |id: &str| st.ranks.get(id).copied().unwrap_or(0) as f64;
        let sig = match st.choices.get("sig").map(String::as_str) {
            Some("Y") => 5.0,
            Some("X") => 1.0,
            _ => 0.0,
        };
        r("low") + 10.0 * r("high") + sig
    }

    #[test]
    fn allocation_respects_thresholds_requirements_and_choices() {
        let gd = GameData2::for_tests();
        let tree = toy();
        let mut calls = 0;
        let st = allocate(&gd, &tree, 5, &mut |st| {
            calls += 1;
            Some(toy_value(st))
        });
        // `high` waits for 3 points in `low`, `sig` for `high`, and takes its better option.
        assert_eq!(st.ranks.get("low"), Some(&3));
        assert_eq!(st.ranks.get("high"), Some(&1));
        assert_eq!(st.ranks.get("sig"), Some(&1));
        assert_eq!(st.choices.get("sig").map(String::as_str), Some("Y"));
        assert_eq!(spent(&tree, &st), 5, "the free node costs nothing");
        assert!(calls > 0);
    }

    #[test]
    fn choice_pass_swaps_to_the_better_option() {
        let gd = GameData2::for_tests();
        let tree = toy();
        let mut st = fresh(&tree);
        st.ranks.extend([("low".to_string(), 3), ("high".to_string(), 1), ("sig".to_string(), 1)]);
        st.choices.insert("sig".into(), "X".into());
        let st = choice_pass(&gd, &tree, st, &mut |st| Some(toy_value(st)));
        assert_eq!(st.choices.get("sig").map(String::as_str), Some("Y"));
    }

    #[test]
    fn the_cap_stops_the_allocation() {
        let gd = GameData2::for_tests();
        let tree = toy();
        let mut left = 3;
        let st = allocate(&gd, &tree, 5, &mut |st| {
            left -= 1;
            (left >= 0).then(|| toy_value(st))
        });
        assert!(spent(&tree, &st) < 5);
    }
}
