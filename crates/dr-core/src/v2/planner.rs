//! Serializable layer between the v2 engine and the UI: the character read from a save, build edits sent back,
//! and the stats, DPS and probe results (`research/patch-27085696/V2-DESIGN.md`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::assumptions as A;
use super::data::{GameData2, STANCES};
use super::combat::{self, Volley};
use super::dps::{self, CardEffects, Distance, Dps2, DpsInput, OathView, SigilKits, copies};
use super::save::{self, Character, OathState, SaveItem, SigilTreeState};
use super::stats::{self, Derived, FORGED, Groups, StatInput, Stats2};
use crate::planner::{Attr, SaveEntry, SkillLevel};

pub(super) const MAIN_TREE: &str = "DT_GENERATED_SkillTree_Main";
const ELVEN_TREE: &str = "DT_ElvenTreeNodes";
const CARDS: &str = "DT_RuptureCards";
const CHAR: &str = "EasyRPG.Attributes.Characteristics.";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ItemView2 {
    /// Equipment slot (save order, `data::SLOT_TAGS`); `None` for the weapon.
    pub slot: Option<u8>,
    pub row: String,
    pub name: String,
    pub rarity: u8,
    pub tier: i64,
    pub icon: Option<String>,
    /// Lines of the item, the monogram aside.
    pub attributes: Vec<Attr>,
    pub sockets: Vec<Option<String>>,
    /// Monogram modifier tag (`EasyRPG.Items.Modifiers.<X>`), stored by the game as a 1.0 line.
    pub monogram: Option<String>,
    pub temper: i64,
    /// Gamble upgrades (`GambleUpgradeAmount`); their gain is already in the line values.
    pub hearts: i64,
    /// Tags of the lines that rolled lucky.
    pub lucky: Vec<String>,
    /// Lines the Runeforge moved onto it (`LineMoves`, legendaries).
    pub line_moves: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct CharacterView2 {
    pub save: String,
    pub name: String,
    pub level: i64,
    pub race: String,
    /// Stance of the weapon in hand (`E_DR_Stance`).
    pub stance: u8,
    /// Allocated points per characteristic tag.
    pub characteristics: BTreeMap<String, f64>,
    pub items: Vec<ItemView2>,
    pub weapon: Option<ItemView2>,
    /// Owned rows of the main tree; rows above level 1 (Endless nodes) in `tree_ranks`.
    pub tree: Vec<String>,
    pub tree_ranks: BTreeMap<String, i64>,
    /// Main tree points left: one at level 1, one a level above 1 and the Scarab trainer's, minus each owned
    /// row's cost x level.
    pub skill_points: i64,
    /// Outer points the save's outer tree nodes cost, and those left (one a level past the last skill point level).
    pub outer_spent: i64,
    pub outer_points: i64,
    /// Oath tree points the character has: unknown (granted by oath XP on a native curve, not read), so `None`.
    pub oath_points: Option<i64>,
    pub oaths: BTreeMap<u8, OathState>,
    pub sigil_kills: BTreeMap<String, i64>,
    pub sigil_trees: BTreeMap<String, SigilTreeState>,
    /// Card id -> copies held (rupture cards and Marks learned).
    pub cards: BTreeMap<String, i64>,
    /// Cards offered at the Card Table (not held).
    pub rolled_cards: Vec<String>,
    /// Elven branch -> flowers planted.
    pub elven: BTreeMap<String, f64>,
    /// Elven tree node -> rank.
    pub elven_nodes: BTreeMap<String, i64>,
    /// Other skill rows (stance skills, crafting) with their level.
    pub skills: Vec<SkillLevel>,
    /// Status effects active when saved (row -> stacks).
    pub status_effects: BTreeMap<String, i64>,
    pub found_rune_words: Vec<String>,
    /// Health and energy when saved.
    pub health: f64,
    pub energy: f64,
}

/// New values for an item: its lines, and optionally its sockets and monogram (`Some(None)` removes it).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ItemEdit {
    #[serde(default)]
    pub attributes: Vec<Attr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockets: Option<Vec<Option<String>>>,
    #[serde(default, deserialize_with = "double_option::deserialize", skip_serializing_if = "Option::is_none")]
    pub monogram: Option<Option<String>>,
}

/// `monogram` absent: keep the item's; `null`: none; a tag: that one.
mod double_option {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
        Option::<String>::deserialize(d).map(Some)
    }
}

/// Monograms the planner models outside the stat rules (combat.rs, dps.rs).
const COMBAT_MONOGRAMS: [&str; 4] = ["Bloodlust.Base", "Bloodlust.DrawLife", "Runelight", "CrimsonThirst"];

/// Oathword rules (`EDROathRule`) the DPS counts (dps.rs); the others are listed as not counted.
pub const OATHWORDS_COUNTED: [&str; 6] = ["RapidRite", "ThanesVerdict", "AnvilCadence", "BrawlersDue", "SteadyAim", "HaleOath"];

/// Game state a computation assumes.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Situation2 {
    /// Oath Mastery level: Paragon and cross charge, and from 27229859 damage and melee armor. 0: from the save's
    /// stance XP when the build has `DRBalanceMastery`.
    #[serde(default)]
    pub oath_mastery: i64,
    /// Heart Stoneskin level (DR toward 50 %). 0: the Fossil's damage reduction bar.
    #[serde(default)]
    pub heart_stoneskin: i64,
    /// Fellowship ranks (not in the local save): Vigor (max health %) and Steadfast (damage reduction %).
    #[serde(default)]
    pub fellowship_vigor: i64,
    #[serde(default)]
    pub fellowship_steadfast: i64,
    /// Where the hits land: near (within 5 m), far (past 6 m) or neither, for the distance bonuses.
    #[serde(default)]
    pub distance: Distance,
    /// Enemies standing in a sigil's reach (its area hits each of them); 0 or 1: one enemy.
    #[serde(default)]
    pub targets: f64,
    /// Bloodlust and Life stacks in combat; `None`: full (100, +10 a copy of ExtraStacks) when the monogram is worn.
    #[serde(default)]
    pub bloodlust_stacks: Option<i64>,
    /// Health below Unbroken's threshold (R-PRISTINE: above 90 %, 75 % with all 4), so its +20 % a copy is off.
    #[serde(default)]
    pub low_health: bool,
}

/// Edits of the loaded character; every `None` keeps the save's value.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BuildInput2 {
    #[serde(default)]
    pub items: BTreeMap<u8, ItemEdit>,
    #[serde(default)]
    pub weapon: Option<ItemEdit>,
    /// Another DT_Items row for the weapon (keeps the lines unless `weapon` sets them).
    #[serde(default)]
    pub weapon_row: Option<String>,
    #[serde(default)]
    pub tree: Option<Vec<String>>,
    #[serde(default)]
    pub tree_ranks: Option<BTreeMap<String, i64>>,
    /// Oaths per stance that differ from the save.
    #[serde(default)]
    pub oaths: BTreeMap<u8, OathState>,
    #[serde(default)]
    pub stance: Option<u8>,
    #[serde(default)]
    pub characteristics: Option<BTreeMap<String, f64>>,
    #[serde(default)]
    pub cards: Option<BTreeMap<String, i64>>,
    #[serde(default)]
    pub elven_nodes: Option<BTreeMap<String, i64>>,
    #[serde(default)]
    pub skills: Option<Vec<SkillLevel>>,
    /// Active status effects (row -> stacks); `None`: the ones of the save.
    #[serde(default)]
    pub status_effects: Option<BTreeMap<String, i64>>,
    /// Extra attributes added as they are.
    #[serde(default)]
    pub effects: Vec<Attr>,
    #[serde(default)]
    pub situation: Situation2,
}

#[derive(Serialize, Clone, Debug)]
pub struct StatsView2 {
    pub attributes: BTreeMap<String, f64>,
    pub derived: Derived,
    /// Damage groups the hit formulas use, and the card multipliers, so every DPS line can be rebuilt.
    pub groups: Groups,
    pub cards: CardEffects,
    pub dps: Dps2,
    /// Every source summed into the attributes before the rules run.
    pub sources: Vec<SourceLine>,
    pub assumptions: Vec<String>,
    pub elapsed_ms: f64,
}

/// One source of an attribute: `item 3`, `weapon`, `tree <row>`, `oath <id>`, `card <id>`, `status <row>`...
#[derive(Serialize, Clone, Debug)]
pub struct SourceLine {
    pub source: String,
    pub tag: String,
    pub value: f64,
}

/// Relative changes (0.01 = +1 %) of adding `delta` of `tag`, or of swapping an item in.
#[derive(Serialize, Clone, Debug)]
pub struct Impact2 {
    pub tag: String,
    pub delta: f64,
    pub dps: f64,
    pub dps_boss: f64,
    pub max_health: f64,
    pub armor: f64,
    pub damage_reduction: f64,
    pub effective_health: f64,
    /// Attributes whose value changed, the probed one aside (0: the effect is invisible to the engine).
    pub changed: usize,
}

/// A stat to probe, possibly in a game state.
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Probe2 {
    Plain(String, f64),
    When { tag: String, delta: f64, when: When2 },
}

/// A game state of a probe: status effects (row, stacks), attributes it grants, a stance.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct When2 {
    #[serde(default)]
    pub status: Vec<(String, i64)>,
    #[serde(default)]
    pub attrs: Vec<(String, f64)>,
    #[serde(default)]
    pub stance: Option<u8>,
    /// The probed effect itself grants the state: the base is measured without it.
    #[serde(default)]
    pub grants: bool,
}

/// An item to try in the build (`evaluate_items`): an inventory or stash item.
#[derive(Deserialize, Clone, Debug)]
pub struct Candidate2 {
    pub row: String,
    pub attributes: Vec<Attr>,
    #[serde(default)]
    pub rarity: u8,
    #[serde(default)]
    pub tier: i64,
    /// Equipment slot; `None` for a weapon.
    pub slot: Option<u8>,
    #[serde(default)]
    pub monogram: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct InvItem2 {
    /// Position in its container.
    pub index: usize,
    #[serde(flatten)]
    pub item: ItemView2,
    pub amount: i64,
    pub locked: bool,
    /// Affix rows (DT_Base_Item_Attributes): inherent ones and each reroll pool.
    pub inherent: Vec<String>,
    pub pools: Vec<Vec<String>>,
    /// Equipment slots the item fits.
    pub slots: Vec<u8>,
    pub weapon: bool,
    pub stance: Option<u8>,
    /// Runeforge Move: the item can give a line (Unique or Flawless armour or jewellery) and the lines it can
    /// give, or it can take one (a legendary armour or jewellery piece).
    pub donor: bool,
    pub movable: Vec<Attr>,
    pub move_target: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Container2 {
    pub id: String,
    /// `inventory`, `stash` or `fort`.
    pub kind: String,
    pub number: usize,
    pub size: usize,
    /// Used slots only.
    pub items: Vec<InvItem2>,
    /// When the game wrote the file (unix seconds).
    pub saved: u64,
}

const ENDLESS_DAMAGE_TAG: &str = "EasyRPG.Attributes.Endless.Damage";
const BASE_ARMOR_TAG: &str = "EasyRPG.Attributes.Base.Armor";
const MAX_HEALTH_PCT_TAG: &str = "EasyRPG.Attributes.Base.MaxHealth%";
const DAMAGE_REDUCTION_TAG: &str = "EasyRPG.Attributes.Base.DamageReduction%";

/// Everything a computation needs, resolved from the save and the build edits.
#[derive(Clone)]
struct Prepared {
    input: StatInput,
    sources: Vec<SourceLine>,
    oath: Option<OathState>,
    cards: BTreeMap<String, i64>,
    mastery: i64,
    distance: Distance,
    kits: BTreeMap<String, SigilKits>,
    volleys: BTreeMap<String, Volley>,
    oathwords: Vec<String>,
    situation: Situation2,
    notes: Vec<String>,
}

struct Measure {
    stats: Stats2,
    dps: Dps2,
}

/// Holds the loaded character and recomputes stats for edited builds.
pub struct Planner2<'g> {
    pub game: &'g GameData2,
    ch: Option<Character>,
}

fn rel(a: f64, b: f64) -> f64 {
    // From a zero baseline any gain counts as +100 % (it must not look useless).
    if b.abs() > 1e-12 {
        a / b - 1.0
    } else if a.abs() > 1e-12 {
        a.signum()
    } else {
        0.0
    }
}

fn impact(tag: &str, delta: f64, base: &Measure, probe: &Measure) -> Impact2 {
    let (d0, d) = (&base.stats.derived, &probe.stats.derived);
    let changed = probe.stats.attributes.iter().filter(|(k, v)| k.as_str() != tag && (base.stats.attributes.get(*k).copied().unwrap_or(0.0) - **v).abs() > 1e-9 * v.abs().max(1.0)).count();
    Impact2 {
        tag: tag.to_string(),
        delta,
        dps: rel(probe.dps.total, base.dps.total),
        dps_boss: rel(probe.dps.total_boss, base.dps.total_boss),
        max_health: rel(d.max_health, d0.max_health),
        armor: rel(d.armor, d0.armor),
        // Damage taken: less is better, so the gain is the relative drop of the share that gets through.
        damage_reduction: rel(1.0 - d0.damage_reduction, 1.0 - d.damage_reduction),
        effective_health: rel(d.effective_health, d0.effective_health),
        changed,
    }
}

impl<'g> Planner2<'g> {
    pub fn new(game: &'g GameData2) -> Planner2<'g> {
        Planner2 { game, ch: None }
    }

    /// Splits the monogram (a monogram modifier line at 1.0) from an item's lines; a retired monogram
    /// (`InUse` false) still shows as the item's.
    pub(super) fn item_view(&self, it: &SaveItem, slot: Option<u8>) -> ItemView2 {
        let is_mod = |t: &str| self.game.modifiers.iter().any(|m| m.tag == t && m.is_monogram());
        let mut monogram = None;
        let mut attributes = Vec::new();
        for a in &it.attributes {
            if monogram.is_none() && is_mod(&a.tag) {
                monogram = Some(a.tag.clone());
            } else {
                attributes.push(a.clone());
            }
        }
        let row = self.game.items.get(&it.row);
        ItemView2 {
            slot,
            row: it.row.clone(),
            name: if it.name.is_empty() { row.map(|r| r.name.clone()).unwrap_or_default() } else { it.name.clone() },
            rarity: it.rarity,
            tier: it.tier,
            icon: row.and_then(|r| r.icon.clone()),
            attributes,
            sockets: it.sockets.clone(),
            monogram,
            temper: it.temper,
            hearts: it.hearts,
            lucky: it.lucky.clone(),
            line_moves: it.line_moves,
        }
    }

    fn character(&self) -> Result<&Character> {
        self.ch.as_ref().context("no save opened")
    }

    pub fn open(&mut self, path: &Path) -> Result<CharacterView2> {
        let ch = save::read_character(path)?;
        let gd = self.game;
        let items = ch.equipment.iter().enumerate().filter_map(|(i, it)| it.as_ref().map(|it| self.item_view(it, Some(i as u8)))).collect();
        let weapon = ch.hotbar.first().cloned().flatten().map(|it| self.item_view(&it, None));
        let stance = weapon.as_ref().and_then(|w| gd.items.get(&w.row)).and_then(|r| r.stance).or_else(|| ch.oaths.keys().next().copied()).unwrap_or(0);
        let level_of = |table: &str| ch.skills.iter().filter(|s| s.table == table).map(|s| (s.row.clone(), s.level)).collect::<BTreeMap<_, _>>();
        let main = level_of(MAIN_TREE);
        let cost = |outer: bool| main.iter().filter(|(r, _)| gd.outer(r).is_some() == outer).map(|(r, l)| gd.skill(MAIN_TREE, r).map(|s| s.points).unwrap_or(1) * l).sum::<i64>();
        let (core_spent, outer_spent) = (cost(false), cost(true));
        let points = earned_points(&ch, gd.last_skill_point_level(), core_spent, outer_spent);
        let view = CharacterView2 {
            save: path.display().to_string(),
            name: ch.name.clone(),
            level: ch.level,
            race: ch.race.clone(),
            stance,
            characteristics: ch.characteristics.clone(),
            items,
            weapon,
            tree: main.keys().cloned().collect(),
            tree_ranks: main.iter().filter(|(_, l)| **l != 1).map(|(r, l)| (r.clone(), *l)).collect(),
            // `GainedSkillPoints` leaves out the point of level 1: the Cerifera saves own `level` rows with
            // `level - 1` gained points, and nothing unspent. Outer rows cost outer points, a pool of their own.
            skill_points: points.core - core_spent,
            outer_spent,
            outer_points: points.outer - outer_spent,
            oath_points: None,
            oaths: ch.oaths.clone(),
            sigil_kills: ch.sigil_trees.iter().map(|(k, v)| (k.clone(), v.kills)).collect(),
            sigil_trees: ch.sigil_trees.clone(),
            cards: level_of(CARDS),
            rolled_cards: ch.rolled_cards.clone(),
            elven: ch.elven_flowers.clone(),
            elven_nodes: level_of(ELVEN_TREE),
            skills: ch
                .skills
                .iter()
                .filter(|s| ![MAIN_TREE, ELVEN_TREE, CARDS].contains(&s.table.as_str()))
                .map(|s| SkillLevel { table: s.table.clone(), row: s.row.clone(), level: s.level })
                .collect(),
            status_effects: ch.status_effects.iter().cloned().collect(),
            found_rune_words: ch.found_rune_words.clone(),
            health: ch.health,
            energy: ch.energy,
        };
        self.ch = Some(ch);
        Ok(view)
    }

    /// Lines of an item as sources: its lines, its monogram at 1.0, both possibly edited.
    fn item_tags(&self, it: Option<&SaveItem>, edit: Option<&ItemEdit>, slot: Option<u8>) -> Vec<(String, f64)> {
        let view = it.map(|it| self.item_view(it, slot));
        let attrs = match (edit, &view) {
            (Some(e), _) => e.attributes.clone(),
            (None, Some(v)) => v.attributes.clone(),
            (None, None) => Vec::new(),
        };
        let monogram = match edit.and_then(|e| e.monogram.clone()) {
            Some(m) => m,
            None => view.and_then(|v| v.monogram),
        };
        // The Forging stays on the item whatever its lines: "worn Forged amounts in <stat>" feed
        // `Attributes.Forged.<stat>` (tag comments of the exe, NATIVE-27181205 1.3).
        let forged = it.filter(|it| it.forged_amount != 0.0 && !matches!(it.forged_stat.as_str(), "" | "None")).map(|it| (format!("{FORGED}{}", it.forged_stat), it.forged_amount));
        attrs.into_iter().map(|a| (a.tag, a.value)).chain(monogram.map(|m| (m, 1.0))).chain(forged).collect()
    }

    fn skill_tags(&self, table: &str, row: &str, level: i64) -> Vec<(String, f64)> {
        self.game.skill(table, row).map(|s| s.bonuses.iter().map(|(t, v)| (t.clone(), v * level as f64)).collect()).unwrap_or_default()
    }

    fn prepare(&self, b: &BuildInput2) -> Result<Prepared> {
        let gd = self.game;
        let ch = self.character()?;
        let mut src: Vec<SourceLine> = Vec::new();
        fn put(src: &mut Vec<SourceLine>, label: &str, tags: impl IntoIterator<Item = (String, f64)>) {
            src.extend(tags.into_iter().map(|(tag, value)| SourceLine { source: label.to_string(), tag, value }));
        }
        let mut notes = Vec::new();
        // Items: the save's, or the build's lines.
        for slot in 0..ch.equipment.len().max(b.items.keys().map(|k| *k as usize + 1).max().unwrap_or(0)) {
            let it = ch.equipment.get(slot).and_then(|x| x.as_ref());
            put(&mut src, &format!("item {slot}"), self.item_tags(it, b.items.get(&(slot as u8)), Some(slot as u8)));
        }
        // The Fossil's bars (27229859): they stay with the worn Fossil whatever the build edits.
        for it in ch.equipment.iter().flatten().filter(|it| !it.heart_xp.is_empty()) {
            put(&mut src, "fossil", stats::fossil_tags(&it.heart_xp));
        }
        // Fellowship ranks (DRBalanceFellowship): their bonuses add to the matching sums.
        let per = |k: &str, d: f64| gd.config_f64("DRBalanceFellowship", k).unwrap_or(d);
        let mut fellowship = Vec::new();
        if b.situation.fellowship_vigor > 0 {
            fellowship.push((MAX_HEALTH_PCT_TAG.to_string(), per("VigorMaxHealthPerRank", 0.02) * b.situation.fellowship_vigor as f64));
        }
        if b.situation.fellowship_steadfast > 0 {
            fellowship.push((DAMAGE_REDUCTION_TAG.to_string(), per("SteadfastDamageReductionPerRank", 0.01) * b.situation.fellowship_steadfast as f64));
        }
        put(&mut src, "fellowship", fellowship);
        let weapon = ch.hotbar.first().and_then(|x| x.as_ref());
        put(&mut src, "weapon", self.item_tags(weapon, b.weapon.as_ref(), None));
        let weapon_row = b.weapon_row.as_deref().or(weapon.map(|w| w.row.as_str()));
        if let Some(r) = b.weapon_row.as_deref()
            && !gd.items.contains_key(r)
        {
            bail!("unknown weapon row {r}");
        }
        let stance = b.stance.or_else(|| weapon_row.and_then(|r| gd.items.get(r)).and_then(|r| r.stance)).or_else(|| ch.oaths.keys().next().copied()).unwrap_or(0);
        // Rune words of the weapon, the chest (slot 1) and the gloves (slot 3), with the build's sockets when edited.
        let mut oathwords: Vec<String> = Vec::new();
        {
            use super::runes::{RuneSlot, words};
            let worn = [(weapon, b.weapon.as_ref(), RuneSlot::Weapon, "weapon"), (ch.equipment.get(1).and_then(|x| x.as_ref()), b.items.get(&1), RuneSlot::Chest, "chest"), (ch.equipment.get(3).and_then(|x| x.as_ref()), b.items.get(&3), RuneSlot::Gloves, "gloves")];
            for (it, edit, slot, label) in worn {
                let Some(it) = it else {
                    continue;
                };
                let sockets = edit.and_then(|e| e.sockets.clone()).unwrap_or_else(|| it.sockets.clone());
                for w in words(gd, it, &sockets, slot, stance, &mut notes) {
                    put(&mut src, &format!("rune word {label} {}", super::runes::stat_name(w.stat)), w.tags);
                }
                for o in super::runes::oathwords(gd, &sockets, slot) {
                    let counted = OATHWORDS_COUNTED.contains(&o.rule.as_str());
                    notes.push(format!("Oathword {} ({label}): {}{}", o.name, o.rule_text, if counted { "" } else { " (not counted)" }));
                    oathwords.push(o.rule.clone());
                }
            }
        }
        for l in src.iter().filter(|l| l.value > 0.0) {
            let Some(name) = l.tag.strip_prefix("EasyRPG.Items.Modifiers.") else {
                continue;
            };
            let deps = gd.attribute(&l.tag).is_some_and(|a| !a.deps.is_empty());
            if !deps && !stats::MODELLED_MONOGRAMS.contains(&name) && !COMBAT_MONOGRAMS.contains(&name) && gd.modifiers.iter().any(|m| m.tag == l.tag) {
                notes.push(format!("Monogram {name} ({}): its effect is in the combat code, not counted", l.source));
            }
        }
        // Main tree, elven tree, other skills: bonus x level.
        let main: BTreeMap<String, i64> = match &b.tree {
            Some(rows) => rows.iter().map(|r| (r.clone(), 1)).collect(),
            None => ch.skills.iter().filter(|s| s.table == MAIN_TREE).map(|s| (s.row.clone(), s.level)).collect(),
        };
        for (row, level) in &main {
            let level = b.tree_ranks.as_ref().and_then(|t| t.get(row)).copied().unwrap_or(*level);
            put(&mut src, &format!("tree {row}"), self.skill_tags(MAIN_TREE, row, level));
        }
        let elven: BTreeMap<String, i64> = b.elven_nodes.clone().unwrap_or_else(|| ch.skills.iter().filter(|s| s.table == ELVEN_TREE).map(|s| (s.row.clone(), s.level)).collect());
        for (row, level) in &elven {
            put(&mut src, &format!("elven {row}"), self.skill_tags(ELVEN_TREE, row, *level));
        }
        let others: Vec<(String, String, i64)> = match &b.skills {
            Some(s) => s.iter().map(|s| (s.table.clone(), s.row.clone(), s.level)).collect(),
            None => ch.skills.iter().filter(|s| ![MAIN_TREE, ELVEN_TREE, CARDS].contains(&s.table.as_str())).map(|s| (s.table.clone(), s.row.clone(), s.level)).collect(),
        };
        for (table, row, level) in &others {
            put(&mut src, &format!("skill {row}"), self.skill_tags(table, row, *level));
        }
        // Stance skills of a save written before build 27181205, which removed their tables: nothing to count, and
        // their +10 % bonuses now come from the oath's free `q` node.
        let gone: BTreeSet<&str> = others.iter().filter(|(t, _, l)| *l > 0 && !gd.skills.contains_key(t)).map(|(t, _, _)| t.as_str()).collect();
        if !gone.is_empty() {
            notes.push(format!("Skills of {} not counted: this build has no such table (stance progression was removed in 27181205)", gone.into_iter().collect::<Vec<_>>().join(", ")));
        }
        // Rupture cards: per copy, and the set bonus with every copy.
        let cards: BTreeMap<String, i64> = b.cards.clone().unwrap_or_else(|| ch.skills.iter().filter(|s| s.table == CARDS).map(|s| (s.row.clone(), s.level)).collect());
        for (id, n) in &cards {
            let Some(c) = gd.skill(CARDS, id) else {
                continue;
            };
            put(&mut src, &format!("card {id}"), c.bonuses.iter().map(|(t, v)| (t.clone(), v * *n as f64)));
            if c.max_level > 0 && *n >= c.max_level {
                put(&mut src, &format!("card {id} set"), c.complete.iter().cloned());
            }
        }
        // Race skills unlocked by level.
        if let Some(race) = gd.races.iter().find(|r| r.id.eq_ignore_ascii_case(&ch.race)) {
            for s in race.skills.iter().filter(|s| ch.level >= s.level) {
                put(&mut src, &format!("race {}", s.name), s.attributes.iter().cloned());
            }
        }
        // Characteristics.
        let chars = b.characteristics.as_ref().unwrap_or(&ch.characteristics);
        put(&mut src, "characteristics", chars.iter().map(|(k, v)| (if k.starts_with(CHAR) { k.clone() } else { format!("{CHAR}{k}") }, *v)));
        // Status effects x stacks (capped at their max).
        let mut status: BTreeMap<String, i64> = b.status_effects.clone().unwrap_or_else(|| ch.status_effects.iter().cloned().collect());
        // Bloodlust and Draw Life monograms: their stacks in combat (full unless the Situation says), not the
        // moment the save was written (Atlantia: 0 or 100 stacks, x4 on the damage between two saves).
        let worn = |src: &[SourceLine], tag: &str| src.iter().filter(|s| s.tag == tag).map(|s| s.value).sum::<f64>();
        // Crimson Thirst: "+15% life steal chance" a copy.
        let thirst = copies(worn(&src, "EasyRPG.Items.Modifiers.CrimsonThirst"));
        if thirst > 0 {
            put(&mut src, "monogram CrimsonThirst", [("EasyRPG.Attributes.DamageSystem.Damage.LifeStealChance%".to_string(), 0.15 * thirst as f64)]);
        }
        if b.status_effects.is_none() {
            let stacks = |max: i64| b.situation.bloodlust_stacks.unwrap_or(max).clamp(0, max);
            let max = combat::BLOODLUST_MAX + 10 * copies(worn(&src, combat::BLOODLUST_EXTRA_TAG)) as i64;
            if worn(&src, combat::BLOODLUST_TAG) > 0.0 {
                status.insert("Buff_Bloodlust".into(), stacks(max));
                notes.push(format!("Bloodlust worn: {} stacks in combat (Situation bloodlust_stacks; the save had {})", stacks(max), ch.status_effects.iter().find(|(r, _)| r == "Buff_Bloodlust").map(|(_, n)| *n).unwrap_or(0)));
            }
            if worn(&src, combat::DRAW_LIFE_TAG) > 0.0 {
                status.insert("Buff_Life".into(), stacks(combat::BLOODLUST_MAX));
            }
        }
        // Buff_Life has no attribute in DT_StatusEffects: Draw Life's text gives +1.5 % max health a stack (its own
        // factor, inferred), and
        // MoreLife.<X> +0.05 % a stack for every 50 of X (the copies of Draw Life do not add, inferred).
        if let Some(n) = status.get("Buff_Life").copied().filter(|n| *n > 0) {
            let chars = b.characteristics.as_ref().unwrap_or(&ch.characteristics);
            let more: f64 = chars
                .iter()
                .map(|(k, v)| {
                    let short = k.rsplit('.').next().unwrap_or(k);
                    copies(worn(&src, &format!("EasyRPG.Items.Modifiers.Bloodlust.MoreLife.{short}"))) as f64 * (v / 50.0).floor() * combat::MORE_LIFE_PER_50
                })
                .sum();
            put(&mut src, "status Buff_Life (Draw Life)", [(stats::LIFE_STACKS_PCT.to_string(), n.min(combat::BLOODLUST_MAX) as f64 * (combat::LIFE_PER_STACK + more))]);
        }
        for (row, n) in &status {
            if let Some(s) = gd.status(row) {
                let n = (*n).clamp(0, s.max_stack.max(1)) as f64;
                put(&mut src, &format!("status {row}"), s.attributes.iter().map(|(t, v)| (t.clone(), v * n)));
            }
        }
        put(&mut src, "effects", b.effects.iter().map(|a| (a.tag.clone(), a.value)));
        // Sigil progression trees (`SigilTrees` of the save, DT_SigilTrees from build 27112094): each answer grants
        // its tag once. Entries name the answer, alone or inside a struct.
        let mut kits: BTreeMap<String, SigilKits> = BTreeMap::new();
        for (sigil, st) in &ch.sigil_trees {
            let tree = gd.sigil_trees.iter().find(|t| t.sigil.eq_ignore_ascii_case(sigil));
            for a in &st.answers {
                let found = tree.and_then(|t| {
                    let names = a.as_str().into_iter().chain(a.as_object().into_iter().flat_map(|o| o.values().filter_map(|v| v.as_str())));
                    names.into_iter().find_map(|n| t.answer(n))
                });
                match found {
                    Some(ans) => {
                        if ans.tag != "None" {
                            put(&mut src, &format!("sigil tree {sigil} {}", ans.id), [(ans.tag.clone(), 1.0)]);
                        }
                        // The charge code reads the rank of these kits (0x4cfceb0); an answer listed again is taken
                        // as one more rank.
                        let k = kits.entry(tree.map(|t| t.sigil.clone()).unwrap_or_else(|| sigil.clone())).or_default();
                        match ans.kit.as_str() {
                            "QuickFire" => k.quick_fire += 1,
                            "StoredFire" => k.stored_fire += 1,
                            _ => {}
                        }
                    }
                    None => notes.push(format!("Sigil tree {sigil}: answer {a} not in DT_SigilTrees")),
                }
            }
        }
        // Hits a fire lands (DT_SigilTrees texts and the answers' points).
        let mut volleys: BTreeMap<String, Volley> = BTreeMap::new();
        for t in &gd.sigil_trees {
            let st = ch.sigil_trees.iter().find(|(k, _)| k.eq_ignore_ascii_case(&t.sigil)).map(|(_, v)| v);
            let v = combat::volley(&t.sigil, Some(t), st);
            if st.is_some() {
                notes.push(format!(
                    "Sigil {}: {:.2} hits a fire ({:?}); answers counted: {}; not counted: {}",
                    t.sigil,
                    v.hits,
                    v.reach,
                    if v.counted.is_empty() { "none".into() } else { v.counted.join(", ") },
                    if v.skipped.is_empty() { "none".into() } else { v.skipped.join(", ") }
                ));
            }
            volleys.insert(t.sigil.clone(), v);
        }
        // The oath of the stance in play.
        let oath = b.oaths.get(&stance).or_else(|| ch.oaths.get(&stance)).cloned();
        // Mastery level: the situation's when set, else (27229859 on) the save's stance XP on the native curve.
        let save_mastery = gd.mastery.as_ref().and_then(|m| Some(m.level_from_xp(*ch.stance_xp.get(&stance)?))).unwrap_or(0);
        let level = if b.situation.oath_mastery > 0 { b.situation.oath_mastery } else { save_mastery };
        let mut mastery = 0;
        let mut paragon = 0;
        if let Some(m) = gd.mastery.as_ref().filter(|_| level > 0) {
            // Bonus builder 0x513ede0: from level 1, tree full or not.
            mastery = level;
            let mut tags = vec![(ENDLESS_DAMAGE_TAG.to_string(), m.damage_per_level * level as f64)];
            if !A::RANGED_STANCES.contains(&stance) {
                tags.push((BASE_ARMOR_TAG.to_string(), m.armour_per_level * level as f64));
            }
            put(&mut src, "oath mastery", tags);
            if b.situation.oath_mastery <= 0 {
                notes.push(format!("Oath Mastery {level}: from the save's stance XP"));
            }
        }
        if let Some(o) = &oath {
            match gd.oath(&o.subclass) {
                Some(tree) => {
                    let view = OathView { tree, state: o };
                    put(&mut src, &format!("oath {}", o.subclass), view.tags(gd));
                    notes.push("Oath tree points available: unknown (oath XP buys them on a native curve, not read)".into());
                    for a in view.idle_lines() {
                        notes.push(format!("Oath node {} ({} attack) has no rank: the attack is not learned, its line's ranked nodes only add their stats", a.id, a.slot.to_lowercase()));
                    }
                    for n in tree.nodes.iter().filter(|n| n.kind == "SigilInsight" && view.rank(&n.id) > 0) {
                        let sigil = view.pick("Sigil", &n.slot).and_then(|id| gd.sigil(&id)).map(|s| s.name.clone()).unwrap_or_else(|| format!("the {} sigil", n.slot.to_lowercase()));
                        notes.push(format!("Sigil Insight {}: +{} points in {sigil}'s tree; only the save's sigil tree answers count", n.id, view.rank(&n.id)));
                    }
                    if let Some(c) = tree.nodes.iter().filter(|n| n.kind == "SigilInsight").find_map(|n| view.choice(&n.id)) {
                        notes.push(format!("Oath state chooses {c} on a Sigil Insight node: a modifier choice from before build 27181205, ignored"));
                    }
                    if view.full() {
                        paragon = level;
                        if gd.mastery.is_none() {
                            mastery = level;
                        }
                    } else if level > 0 {
                        notes.push(if gd.mastery.is_some() { "Paragon ignored: the oath tree is not full".into() } else { "Oath Mastery ignored: the oath tree is not full".into() });
                    }
                }
                None => notes.push(format!("Unknown oath {}", o.subclass)),
            }
        }
        Ok(Prepared {
            input: StatInput { level: ch.level, stance, tags: src.iter().map(|s| (s.tag.clone(), s.value)).collect(), paragon, heart_stoneskin: b.situation.heart_stoneskin.max(0), campaign: ch.best_rupture },
            sources: src,
            oath,
            cards,
            mastery,
            distance: b.situation.distance,
            kits,
            volleys,
            oathwords,
            situation: b.situation.clone(),
            notes,
        })
    }

    /// The loaded character.
    pub(super) fn loaded(&self) -> Result<&Character> {
        self.character()
    }

    /// Damage of a build without the stat view and assumption lines: what the optimizer measures many times.
    pub(super) fn quick_dps(&self, b: &BuildInput2) -> Result<(Dps2, Derived)> {
        let p = self.prepare(b)?;
        let m = self.measure(&p, &mut Vec::new());
        Ok((m.dps, m.stats.derived))
    }

    fn measure(&self, p: &Prepared, notes: &mut Vec<String>) -> Measure {
        let gd = self.game;
        let stats = stats::compute(gd, &p.input);
        let oath = p.oath.as_ref().and_then(|o| gd.oath(&o.subclass).map(|tree| OathView { tree, state: o }));
        let mut cards = dps::card_effects(gd, &p.cards);
        let n = |id: &str| p.cards.get(id).copied().unwrap_or(0).max(0);
        // Unbroken (R-PRISTINE): +20 % damage a copy while health is high, a Situation condition. The 13 December
        // patch: "Unbroken's buff now shows your real bonus for the copies you hold (+40%, +60%, +80%)".
        if n("R-PRISTINE") > 0 && !p.situation.low_health {
            cards.more *= 1.0 + combat::PRISTINE_DAMAGE * n("R-PRISTINE") as f64;
        }
        let has = |tag: &str| stats.attributes.get(tag).is_some_and(|v| *v > 0.0);
        let picks: Vec<String> = oath.as_ref().map(|o| ["Primary", "Secondary"].iter().filter_map(|s| o.pick("Attack", s)).collect()).unwrap_or_default();
        let army = combat::army(gd, &picks.iter().map(String::as_str).collect::<Vec<_>>(), has);
        // Warlord's Banner (R-BANNER): minions +15 % while 3 of them stand (2 with all 4).
        let standing: i64 = army.iter().map(|a| a.count).sum();
        let banner = if n("R-BANNER") > 0 && standing >= if n("R-BANNER") >= 4 { 2 } else { 3 } { 1.0 + combat::BANNER_DAMAGE } else { 1.0 };
        let input = DpsInput {
            stats: &stats,
            oath,
            cards,
            mastery: p.mastery,
            stance: p.input.stance,
            distance: p.distance,
            kits: p.kits.clone(),
            volleys: p.volleys.clone(),
            targets: p.situation.targets.max(1.0),
            army,
            minion_more: banner,
            oathwords: p.oathwords.clone(),
            high_health: !p.situation.low_health,
            surge: match n("R-SURGE") {
                0 => 0,
                1..=3 => 1,
                _ => 2,
            },
        };
        let dps = dps::compute(gd, &input, notes);
        Measure { stats, dps }
    }

    pub fn compute(&mut self, b: &BuildInput2) -> Result<StatsView2> {
        let t0 = Instant::now();
        let p = self.prepare(b)?;
        let mut notes = p.notes.clone();
        let m = self.measure(&p, &mut notes);
        let mut assumptions = A::base_lines(self.game);
        if !self.game.missing.is_empty() {
            assumptions.push(format!("Tables missing from this extraction (their sources count as 0): {}", self.game.missing.join(", ")));
        }
        if self.game.base_attributes.is_empty() {
            assumptions.push("No BP_Character_Player base attributes: base max health, energy, regeneration, damage and crit count as 0".into());
        }
        notes.sort();
        notes.dedup();
        assumptions.extend(notes);
        Ok(StatsView2 {
            cards: dps::card_effects(self.game, &p.cards),
            attributes: m.stats.attributes,
            derived: m.stats.derived,
            groups: m.stats.groups,
            dps: m.dps,
            sources: p.sources,
            assumptions,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Relative gain of each probe (`+delta` of a tag, possibly in a game state) over the build `b`.
    pub fn analyze(&mut self, b: &BuildInput2, probes: &[Probe2]) -> Result<Vec<Impact2>> {
        let p = self.prepare(b)?;
        let mut bases: HashMap<String, Measure> = HashMap::new();
        let mut out = Vec::with_capacity(probes.len());
        let mut sink = Vec::new();
        for probe in probes {
            let (tag, delta, when) = match probe {
                Probe2::Plain(t, d) => (t.as_str(), *d, None),
                Probe2::When { tag, delta, when } => (tag.as_str(), *delta, Some(when)),
            };
            let mut s = p.clone();
            // The base is measured in the state, unless the probed effect is what grants it.
            let base_when = when.filter(|w| !w.grants);
            if let Some(w) = base_when {
                self.apply_when(w, &mut s);
            }
            let key = base_when.map(|w| serde_json::to_string(w).unwrap_or_default()).unwrap_or_default();
            if !bases.contains_key(&key) {
                let m = self.measure(&s, &mut sink);
                bases.insert(key.clone(), m);
            }
            if let Some(w) = when.filter(|w| w.grants) {
                self.apply_when(w, &mut s);
            }
            s.input.tags.push((tag.to_string(), delta));
            let m = self.measure(&s, &mut sink);
            out.push(impact(tag, delta, &bases[&key], &m));
        }
        Ok(out)
    }

    fn apply_when(&self, w: &When2, p: &mut Prepared) {
        for (row, n) in &w.status {
            if let Some(s) = self.game.status(row) {
                p.input.tags.extend(s.attributes.iter().map(|(t, v)| (t.clone(), v * *n as f64)));
            }
        }
        p.input.tags.extend(w.attrs.iter().cloned());
        if let Some(st) = w.stance {
            p.input.stance = st;
        }
    }

    /// What each item would change if it replaced the one in its slot (a weapon: the weapon in hand, and the
    /// stance follows it unless the build sets one). Impacts are relative to the build `b`.
    pub fn evaluate_items(&mut self, b: &BuildInput2, items: &[Candidate2]) -> Result<Vec<Impact2>> {
        let base_p = self.prepare(b)?;
        let mut sink = Vec::new();
        let base = self.measure(&base_p, &mut sink);
        let mut out = Vec::with_capacity(items.len());
        for c in items {
            let mut b2 = b.clone();
            let edit = ItemEdit { attributes: c.attributes.clone(), sockets: None, monogram: Some(c.monogram.clone()) };
            match c.slot {
                Some(slot) if (slot as usize) < self.character()?.equipment.len() => {
                    b2.items.insert(slot, edit);
                }
                Some(slot) => bail!("no equipment slot {slot}"),
                None => {
                    if !self.game.items.contains_key(&c.row) {
                        bail!("unknown weapon row {}", c.row);
                    }
                    b2.weapon = Some(edit);
                    b2.weapon_row = Some(c.row.clone());
                }
            }
            let p = self.prepare(&b2).with_context(|| format!("item {}", c.row))?;
            let m = self.measure(&p, &mut sink);
            out.push(impact(&c.row, 0.0, &base, &m));
        }
        Ok(out)
    }

    /// The bag, the shared stash tabs and the fort containers of a save (used slots only).
    pub fn inventory(&self, path: &Path) -> Result<Vec<Container2>> {
        let ch = save::read_character(path)?;
        let gd = self.game;
        let raw = save::read_containers(path, &ch)?;
        Ok(raw
            .into_iter()
            .map(|c| {
                let size = c.items.len();
                let items = c
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(index, it)| {
                        let it = it.as_ref()?;
                        let row = gd.items.get(&it.row);
                        let slots = row.map(|r| r.slots.clone()).unwrap_or_default();
                        let weapon = row.is_some_and(|r| r.stance.is_some());
                        let view = self.item_view(it, None);
                        let donor = super::runeforge::can_donate(it.rarity, weapon, &slots);
                        let movable = if donor { view.attributes.iter().filter(|a| super::runeforge::movable(gd, &a.tag)).cloned().collect() } else { Vec::new() };
                        let move_target = super::runeforge::can_receive(it.rarity, weapon, &slots);
                        Some(InvItem2 {
                            index,
                            item: view,
                            amount: it.amount,
                            locked: it.locked,
                            inherent: it.inherent.clone(),
                            pools: it.pools.clone(),
                            slots,
                            weapon,
                            stance: row.and_then(|r| r.stance),
                            donor,
                            movable,
                            move_target,
                        })
                    })
                    .collect();
                Container2 { id: c.id, kind: c.kind, number: c.number, size, items, saved: c.saved }
            })
            .collect())
    }
}

/// Oath-generation character saves in `dir` (skips backups, world saves, stashes and saves of the previous
/// generation), most recent first.
pub fn list_saves(dir: &Path) -> Result<Vec<SaveEntry>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !n.ends_with(".sav") || n.contains("_BU") || n.contains("_WRL") || n.starts_with("stash_") {
            continue;
        }
        // Only the new generation has sworn oaths; older saves fail to parse with uesave 0.7 or lack them.
        let Ok(json) = save::load_json(&p) else {
            continue;
        };
        if json.get("StanceOaths").is_none() {
            continue;
        }
        let pd = &json["PlayerData"];
        let modified = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        out.push(SaveEntry { path: p.display().to_string(), name: pd["playerName"].as_str().unwrap_or("").to_string(), level: pd["Level"].as_i64().unwrap_or(0), modified });
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.modified));
    Ok(out)
}

/// `E_DR_Stance` name of a value, for messages.
/// Main tree points the character has earned: one at level 1, one a level above 1, and the Scarab trainer's.
/// GainedSkillPoints stops at 199 (level 200), yet the level 218 and 219 Cerifera saves spend exactly
/// level + 1 with their one Scarab point, so the level count goes on past 200.
fn available_skill_points(ch: &Character) -> i64 {
    1 + ch.skill_points.max(ch.level - 1) + ch.scarab_skill_points
}

struct Earned {
    core: i64,
    outer: i64,
}

/// Skill points and outer points earned. With an outer tree (`last` = its last skill point level), skill points
/// stop there and each level past it gives an outer point; a save with no outer node that spends more skill
/// points than that predates the outer tree, and keeps the old count.
fn earned_points(ch: &Character, last: Option<i64>, core_spent: i64, outer_spent: i64) -> Earned {
    let old = available_skill_points(ch);
    let Some(last) = last else { return Earned { core: old, outer: 0 } };
    let core = 1 + (ch.level - 1).min(last - 1).max(0) + ch.scarab_skill_points;
    let outer = (ch.level - last).max(0);
    if outer_spent == 0 && core_spent > core {
        return Earned { core: old, outer: 0 };
    }
    Earned { core, outer }
}

pub fn stance_name(stance: u8) -> &'static str {
    STANCES.get(stance as usize).copied().unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2::stats::ArmorBalance;

    /// The FORMAT 4 root (`DR_PLANNER_V2_ROOT`, else the dev root) and the oath-generation saves of the game's
    /// save folder; `None` when either is missing, and the test is skipped.
    fn fixtures() -> Option<(GameData2, Vec<SaveEntry>)> {
        let root = std::env::var_os("DR_PLANNER_V2_ROOT").map(std::path::PathBuf::from).or_else(|| dirs::home_dir().map(|h| h.join(".cache/dr-planner/v2root")))?;
        if !crate::v2::is_v2(&root) {
            eprintln!("skipped: no FORMAT 4 data at {}", root.display());
            return None;
        }
        let saves = list_saves(&crate::planner::default_save_dir()).unwrap_or_default();
        if saves.is_empty() {
            eprintln!("skipped: no oath-generation save");
            return None;
        }
        Some((GameData2::load(&root, "en").expect("v2 data loads"), saves))
    }

    #[test]
    fn real_saves_optimize() {
        let Some((gd, saves)) = fixtures() else {
            return;
        };
        for s in saves {
            let mut p = Planner2::new(&gd);
            p.open(s.path.as_ref()).expect("save opens");
            let o = p.optimize(&BuildInput2::default(), &super::super::optimize::OptimizeOpts::default()).expect("optimize");
            eprintln!("{}: {} results, {} evaluations in {:.0} ms", s.path, o.results.len(), o.evaluated, o.elapsed_ms);
            assert!(o.evaluated > 0 && !o.baseline.dps_split.is_empty());
            for r in &o.results {
                assert!(r.value > o.baseline_value && !r.changes.is_empty(), "{}: a result is a change for the better", r.label);
                // A result is a build the planner computes to the same value.
                let again = p.compute(&r.build).expect("compute").dps.total;
                assert!((again - r.value).abs() < 1e-6 * r.value, "{}: {again} vs {}", r.label, r.value);
            }
        }
    }

    #[test]
    fn real_saves_compute() {
        let Some((gd, saves)) = fixtures() else {
            return;
        };
        let catalog = super::super::Catalog2::build(&gd);
        assert!(!catalog.oaths.is_empty() && !catalog.sigils.is_empty() && !catalog.skill_tree.nodes.is_empty());
        let armor = ArmorBalance::of(&gd);
        for s in saves {
            let mut p = Planner2::new(&gd);
            let ch = p.open(s.path.as_ref()).expect("save opens");
            assert!(ch.level > 0 && ch.oaths.contains_key(&ch.stance), "{}: oath of the weapon's stance", ch.name);
            assert!(ch.skill_points >= 0, "{}: {} skill points left", ch.name, ch.skill_points);
            // Flawless armor lines are 2 x ArmorLine(tier) (DRBalanceArmor), unless gambled or lucky.
            const ARMOR: &str = "EasyRPG.Attributes.Base.Armor";
            for it in ch.items.iter().filter(|i| i.rarity == 4 && i.hearts == 0 && !i.lucky.iter().any(|l| l == ARMOR)) {
                if let Some(a) = it.attributes.iter().find(|a| a.tag == ARMOR) {
                    assert!((a.value - 2.0 * armor.line(it.tier)).abs() < 0.01, "{} armor {} at tier {}", it.name, a.value, it.tier);
                }
            }
            let st = p.compute(&BuildInput2::default()).expect("compute");
            let d = &st.derived;
            eprintln!(
                "{} L{}: health {:.1} (saved {:.1}), energy {:.1} (saved {:.1}), dps {:.0} / boss {:.0}",
                ch.name, ch.level, d.max_health, ch.health, d.max_energy, ch.energy, st.dps.total, st.dps.total_boss
            );
            assert!(st.dps.total > 0.0 && st.dps.total_boss >= st.dps.total);
            assert!(!st.dps.attacks.is_empty());
            // A new character has no sigil until its oath tree reaches the sigil row.
            if ch.sigil_kills.values().any(|&k| k > 0) {
                assert!(!st.dps.sigils.is_empty());
            }
            // Saved in town with full bars: the save's energy is the max energy, its health the max health
            // (within the fitted level bonus). A save written mid-fight has a bar refilling (114.7 of 120 energy
            // with a third of the health): both bars must look full before either is checked.
            let full = ch.energy > 0.9 * d.max_energy && ch.health > 0.9 * d.max_health;
            if full {
                assert!((d.max_energy - ch.energy).abs() < 0.01 * ch.energy, "max energy");
            }
            if full {
                assert!((d.max_health - ch.health).abs() < 0.03 * ch.health, "max health");
            }
            let probes = [Probe2::Plain("EasyRPG.Attributes.Base.Damage".into(), 10.0), Probe2::Plain("EasyRPG.Attributes.Base.MaxHealth".into(), 100.0)];
            let imp = p.analyze(&BuildInput2::default(), &probes).expect("analyze");
            assert!(imp[0].dps > 0.0 && imp[1].max_health > 0.0 && imp[1].dps == 0.0);
            let inv = p.inventory(s.path.as_ref()).expect("inventory");
            assert_eq!(inv[0].kind, "inventory");
            if let Some(w) = &ch.weapon {
                let same = Candidate2 { row: w.row.clone(), attributes: w.attributes.clone(), rarity: w.rarity, tier: w.tier, slot: None, monogram: w.monogram.clone() };
                let imp = p.evaluate_items(&BuildInput2::default(), &[same]).expect("evaluate");
                assert!(imp[0].dps.abs() < 1e-9, "the weapon in hand changes nothing");
            }
        }
    }
}
