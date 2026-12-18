//! Game data of the oath generation: a table index over `data/extracted/tables` (found by asset name, whatever
//! the folder layout), localised texts, the balance config, and typed views of the tables the engine reads.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value as Json;

use super::assumptions as A;
use crate::catalog::asset_path;
use crate::gamedata::fix_numbers;
use crate::value::short_field;

/// `E_DR_Stance` names by value (native enum, usmap of build 27085696).
pub const STANCES: [&str; 9] = ["Common", "Sword", "Tool", "Spear", "TwoHanded", "Polearm", "Bow", "Magic", "Scythe"];
/// `E_DR_Rarity` names by value.
pub const RARITIES: [&str; 5] = ["Normal", "Magic", "Unique", "Legendary", "Flawless"];
/// Equipment slots in the order of the save's `EquipmentItems` (as `E_EquipmentSlot` of the previous build),
/// named by their `EasyRPG.Items.Equipment.<X>` item tag.
pub const SLOT_TAGS: [&str; 16] = ["Head", "Body", "Pants", "Hands", "Feet", "Backpack", "Ring1", "Ring2", "Neck", "Bracers", "Heart", "Goblet", "Horn", "Trinket", "Pet", "Belt"];

pub fn stance_value(name: &str) -> Option<u8> {
    let n = name.rsplit("::").next().unwrap_or(name);
    STANCES.iter().position(|s| *s == n).map(|i| i as u8)
}

pub fn rarity_value(name: &str) -> u8 {
    let n = name.rsplit("::").next().unwrap_or(name);
    RARITIES.iter().position(|s| *s == n).unwrap_or(0) as u8
}

/// `Enum::Value` -> `Value`.
pub fn enum_tail(v: &Json) -> String {
    let s = v.as_str().unwrap_or("");
    s.rsplit("::").next().unwrap_or(s).to_string()
}

/// A `GameplayTag` struct (`{TagName}`) or a bare tag string.
pub fn tag_of(v: &Json) -> String {
    v["TagName"].as_str().or(v.as_str()).unwrap_or("None").to_string()
}

/// `[{GameplayTag, Value}]` -> (tag, value), without the empty `None` entries.
pub fn attr_list(v: &Json) -> Vec<(String, f64)> {
    v.as_array().into_iter().flatten().map(|a| (tag_of(&a["GameplayTag"]), a["Value"].as_f64().unwrap_or(0.0))).filter(|(t, _)| t != "None").collect()
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

fn opt_name(v: &Json) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty() && *s != "None").map(str::to_string)
}

/// Content path of an icon reference (`AssetPathName` of soft references, `ObjectPath` of hard ones).
fn icon_ref(v: &Json) -> Option<&str> {
    v["AssetPathName"].as_str().or(v["ObjectPath"].as_str()).filter(|s| !s.is_empty() && *s != "None")
}

fn shorten(v: &Json) -> Json {
    match v {
        Json::Object(m) => Json::Object(m.iter().map(|(k, x)| (short_field(k).to_string(), shorten(x))).collect()),
        Json::Array(a) => Json::Array(a.iter().map(shorten).collect()),
        other => other.clone(),
    }
}

#[derive(Clone, Debug)]
pub struct AttrRow {
    pub tag: String,
    pub name: String,
    pub desc: String,
    /// `E_DR_AttributeValueType`: Integer, Float, Percent, NaN.
    pub value_type: String,
    pub visible: bool,
    pub show_as_modifier: bool,
    /// AttributeDependencies: each (target, factor) receives factor x this attribute.
    pub deps: Vec<(String, f64)>,
    pub digits: i64,
}

#[derive(Clone, Debug)]
pub struct ItemRow {
    pub row: String,
    pub name: String,
    pub icon: Option<String>,
    pub tags: Vec<String>,
    pub rarity: u8,
    /// Stance of a weapon (`EasyRPG.Items.Stance.<X>` with a `Weapon.<X>` tag).
    pub stance: Option<u8>,
    /// Equipment slots the item fits (rings fit both).
    pub slots: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct AffixRow {
    pub row: String,
    pub tag: String,
    pub value: f64,
    pub per_level: f64,
    pub rollable: bool,
    pub min_item_level: i64,
    pub icon: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ModifierRow {
    pub tag: String,
    /// Equipment slots of the monogram (`E_DR_EquipmentSlot` name mapped to the save order).
    pub slots: Vec<u8>,
    pub in_use: bool,
    pub weapon: bool,
}

impl ModifierRow {
    /// A monogram an item can carry: an `Items.Modifiers` row for armour or jewellery. The `OnlyWeapon` rows of
    /// DT_Equipment_Modifiers are sigil upgrades (picked in DT_SigilTrees) or retired T6 lines, and since
    /// 27112094 weapons take no monogram ("Only helmets, boots, pants, relics, amulets, bracers and rings take
    /// monograms", FDRMonogramBook; ST_MonogramStation still names weapons but is no longer used for it).
    pub fn is_monogram(&self) -> bool {
        !self.weapon && self.tag.starts_with("EasyRPG.Items.Modifiers.")
    }
}

#[derive(Clone, Debug)]
pub struct RuneRow {
    pub row: String,
    pub band: String,
    pub element: String,
    pub ladder: i64,
}

/// A minion kind (DT_MinionInfo): its share of the summoner's damage and its seconds between attacks.
#[derive(Clone, Debug)]
pub struct MinionRow {
    pub row: String,
    /// DT_StatusEffects row that counts it on the player (`Summon_*`, stacks = how many stand).
    pub status: String,
    pub damage_scale: f64,
    /// AttackInterval X..Y seconds.
    pub interval: (f64, f64),
}

/// What a weapon attack summons (DT_MinionGroups, keyed by attack row): the group, and the one it summons
/// while the player holds `empowered_tag`.
#[derive(Clone, Debug)]
pub struct MinionGroupRow {
    pub attack: String,
    pub empowered_tag: String,
    pub group: Vec<(String, i64)>,
    pub empowered: Vec<(String, i64)>,
}

#[derive(Clone, Debug)]
pub struct OathwordRow {
    pub id: String,
    pub slot: String,
    pub runes: Vec<String>,
    pub rule: String,
    pub name: String,
    pub rule_text: String,
}

#[derive(Clone, Debug)]
pub struct NodeEffectRow {
    /// `EDRNodeEffectTarget`: Tag, AttackDamageBonus, AttackEnergy, SigilsDamage, ChosenModifier.
    pub target: String,
    pub tag: String,
    pub per_rank: f64,
}

#[derive(Clone, Debug, Default)]
pub struct OathNodeRow {
    pub id: String,
    /// `EDRSubclassNodeKind`: Stat, Attack, Sigil, Modifier, Notable, Capstone; `SigilInsight` for a Modifier node
    /// without a ChosenModifier effect (build 27181205: "+1 point in your primary sigil's tree" per rank).
    pub kind: String,
    /// `EDRSubclassSlot`: None, Primary, Secondary.
    pub slot: String,
    pub row_points: i64,
    pub column: i64,
    pub ranks: i64,
    pub free: bool,
    pub requires: Option<String>,
    pub name: String,
    pub text: String,
    pub cap: Option<String>,
    pub class: String,
    pub effects: Vec<NodeEffectRow>,
    pub attack_options: Vec<String>,
    pub sigil_options: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct OathRow {
    pub id: String,
    pub stance: u8,
    pub order: i64,
    pub name: String,
    pub theme: String,
    pub fantasy: String,
    pub icon: Option<String>,
    pub background: Option<String>,
    pub basic_attack: String,
    pub basic_attack_multiplier: f64,
    pub nodes: Vec<OathNodeRow>,
}

#[derive(Clone, Debug)]
pub struct SigilRow {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub element: String,
    pub damage_tag: String,
    pub damage_mult: f64,
    pub bonus_tag: String,
    /// `OffhandCategories.<Family>` short names.
    pub families: Vec<String>,
    pub modifiers: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AttackRow {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub stance: u8,
    pub primary: bool,
    pub anim: String,
    pub play_rate: f64,
    pub affected_by_attack_speed: bool,
    pub energy: f64,
    pub damage_mult: f64,
    pub damage_bonus_tag: String,
    pub energy_reduction_tag: String,
    pub oath_cast_scale: f64,
}

/// A row of a skill-like table (main tree, elven tree, rupture cards, stance skills): bonus per level.
#[derive(Clone, Debug)]
pub struct SkillRow {
    pub table: String,
    pub row: String,
    pub name: String,
    pub title: String,
    pub desc: String,
    pub icon: Option<String>,
    /// 0: no cap (endless nodes, stance mastery).
    pub max_level: i64,
    /// Skill points one level costs.
    pub points: i64,
    pub bonuses: Vec<(String, f64)>,
    /// Rupture cards: bonus once every copy is held.
    pub complete: Vec<(String, f64)>,
    /// Rupture cards: `EDRRuptureCardKind` (Common, Rare, Lord, Mark).
    pub kind: String,
}

#[derive(Clone, Debug)]
pub struct StatusRow {
    pub row: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub max_stack: i64,
    pub duration: f64,
    pub positive: bool,
    pub attributes: Vec<(String, f64)>,
}

#[derive(Clone, Debug)]
pub struct RaceRow {
    /// Save name (`E_DR_CharacterRace::Orc` -> `Orc`).
    pub id: String,
    pub name: String,
    pub skills: Vec<RacialSkill>,
}

/// Attributes a race gains from a character level on.
#[derive(Clone, Debug)]
pub struct RacialSkill {
    pub level: i64,
    pub name: String,
    pub attributes: Vec<(String, f64)>,
}

/// One answer of a sigil tree question (DT_SigilTrees, build 27112094): the tag it grants and the native
/// behaviour (`Kit`) it switches on.
#[derive(Clone, Debug, Serialize)]
pub struct SigilAnswerRow {
    pub id: String,
    pub name: String,
    pub text: String,
    /// What each point past the first adds (`More`).
    pub more: String,
    pub tag: String,
    pub kit: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SigilQuestionRow {
    pub key: String,
    pub question: String,
    /// Rune band that opens the question (`None` for the first ones).
    pub rune: String,
    pub answers: Vec<SigilAnswerRow>,
    pub leaf: Option<SigilAnswerRow>,
}

/// A sigil's progression tree, filled by its kills (`SigilTrees` of the save).
#[derive(Clone, Debug, Serialize)]
pub struct SigilTreeRow {
    pub sigil: String,
    pub name: String,
    pub spirit: String,
    pub deep_tag: String,
    pub questions: Vec<SigilQuestionRow>,
}

impl SigilTreeRow {
    /// Answers or leaves by id (the save's `Answers` entries name them).
    pub fn answer(&self, id: &str) -> Option<&SigilAnswerRow> {
        self.questions.iter().flat_map(|q| q.answers.iter().chain(&q.leaf)).find(|a| a.id.eq_ignore_ascii_case(id) || a.tag == id)
    }
}

#[derive(Clone, Debug)]
pub struct HookEffectRow {
    pub trigger: String,
    pub attack_rows: Vec<String>,
    pub every: i64,
    pub chance: f64,
    pub verb: String,
    pub damage_scale: f64,
    pub fixed_multiplier: f64,
    pub max_active: i64,
    /// `SummonMinion`: the DT_MinionInfo row it calls, and how long each one stands.
    pub minion_row: String,
    pub seconds: f64,
}

#[derive(Clone, Debug)]
pub struct TreeLayoutNode {
    pub id: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub icon: Option<String>,
    /// The node's skill row (DA_SkillTree: the node id itself).
    pub row: Option<String>,
    /// Rows of a choice node's options; empty when the layout does not list them.
    pub options: Vec<String>,
    /// Outer tree (build 27136414+): the branch it belongs to (its Endless node's id), its step (1-6 the path,
    /// 7 the Endless node) and the core hub the branch hangs on. Outer nodes cost outer points, not skill points.
    pub outer: Option<OuterPlace>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OuterPlace {
    pub branch: String,
    pub step: i64,
    pub anchor: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct TreeLayout {
    pub canvas: (f64, f64),
    pub start: String,
    pub nodes: Vec<TreeLayoutNode>,
    pub links: Vec<(String, String)>,
}

pub struct GameData2 {
    pub root: PathBuf,
    pub lang: String,
    pub build: String,
    tables: HashMap<String, PathBuf>,
    /// (namespace, key) -> text in `lang`, then English.
    texts: HashMap<(String, String), String>,
    english: HashMap<(String, String), String>,
    /// `[section]` -> key -> raw values in file order, from the config ini files (an array key, `+Key=`, has
    /// one per line).
    pub config: HashMap<String, HashMap<String, Vec<String>>>,
    /// Sigil charge gates (`DRBalanceChargeGates`).
    pub charge_gates: ChargeGates,
    /// Per-sigil and per-attack scales (`DRBalanceSigils`).
    pub sigil_balance: SigilBalance,
    /// Oath Mastery (`DRBalanceMastery`, new in 27229859); `None` on older builds.
    pub mastery: Option<MasteryBalance>,
    pub attributes: Vec<AttrRow>,
    pub items: HashMap<String, ItemRow>,
    pub affixes: Vec<AffixRow>,
    pub modifiers: Vec<ModifierRow>,
    pub runes: Vec<RuneRow>,
    pub oathwords: Vec<OathwordRow>,
    /// Necromancer minions (DT_MinionInfo) and what each attack summons (DT_MinionGroups); empty when absent.
    pub minions: Vec<MinionRow>,
    pub minion_groups: Vec<MinionGroupRow>,
    pub oaths: Vec<OathRow>,
    pub sigils: Vec<SigilRow>,
    pub attacks: Vec<AttackRow>,
    /// Every skill-like row by table asset name, then row name.
    pub skills: HashMap<String, BTreeMap<String, SkillRow>>,
    pub status_effects: Vec<StatusRow>,
    pub races: Vec<RaceRow>,
    /// `"<oath>.<node>"` -> hook effects (DT_SubClassHooks_*).
    pub hooks: HashMap<String, Vec<HookEffectRow>>,
    pub sigil_trees: Vec<SigilTreeRow>,
    /// BP_Character_Player's DRAttributesComponent `BaseAttributes`.
    pub base_attributes: Vec<(String, f64)>,
    pub tree: TreeLayout,
    /// Attack animation timings by animation path (`attack_anims.json` of the extraction, when present).
    pub anims: HashMap<String, AnimTiming>,
    /// Basic combo of each stance, from BP_Character_Player's `FirstAttackAnim<Stance>` chained by the
    /// animations' `next`.
    pub combos: HashMap<u8, Vec<ComboStep>>,
    /// Tables the engine reads that are missing or empty in this extraction (reported with the stats).
    pub missing: Vec<String>,
    /// Whether the build still has stance progression (any `DT_Skills_*` table). Build 27181205 removed it, and
    /// its native code also drops the energy regeneration cap of 30 and adds the Steel Guard rule
    /// (NATIVE-27181205 2.5): the data marks which rules apply.
    pub stance_progression: bool,
}

/// Timing of an attack animation (seconds at play rate 1): when the hit lands and the next action may start.
#[derive(Clone, Debug, Default)]
pub struct AnimTiming {
    pub finish: f64,
    pub rate: f64,
    /// Basic combo: when the next swing may start, the next swing and how it plays.
    pub cont: Option<f64>,
    pub next: Option<String>,
    pub next_play_rate: f64,
    pub next_attack_speed: bool,
}

/// One swing of a stance's basic combo: the next swing starts `time` s into `anim`, played at
/// `rate` x (`play_rate` + attack speed when `attack_speed`).
#[derive(Clone, Debug)]
pub struct ComboStep {
    pub anim: String,
    pub time: f64,
    pub rate: f64,
    pub play_rate: f64,
    pub attack_speed: bool,
}

/// Key of an animation: its package path without the export index, in the `/Game/` form, so that the
/// extraction's `ProjectAlpha/Content/X/Y` and the tables' `ProjectAlpha/Content/X/Y.4` or `/Game/X/Y.Y` meet
/// (v1 strips the index the same way, `ObjectPath.split('.')`).
pub fn anim_key(path: &str) -> String {
    let p = path.split('.').next().unwrap_or(path);
    match p.strip_prefix("ProjectAlpha/Content/") {
        Some(rest) => format!("/Game/{rest}"),
        None => p.to_string(),
    }
}

/// Skill-like tables read by name (main tree, elven tree, cards, stance skills of every weapon).
pub const SKILL_TABLES: [&str; 11] = [
    "DT_GENERATED_SkillTree_Main",
    "DT_ElvenTreeNodes",
    "DT_RuptureCards",
    "DT_Skills_OneHand",
    "DT_Skills_TwoHand",
    "DT_Skills_Spear",
    "DT_Skills_Mauls",
    "DT_Skills_Archery",
    "DT_Skills_Magery",
    "DT_Skills_Unarmed",
    "DT_Skills_Scythe",
];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        // Follows symlinks: the dev root links the raw export.
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
}

/// UE config: `Key=` sets a value, `+Key=` / `.Key=` add one to an array, `-Key=` removes one, `!Key=` clears it.
fn parse_ini(text: &str, into: &mut HashMap<String, HashMap<String, Vec<String>>>) {
    let mut section = String::new();
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with(';')) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
        } else if let Some((k, v)) = line.split_once('=') {
            let (k, v) = (k.trim(), v.trim().to_string());
            let key = k.trim_start_matches(['+', '-', '.', '!']).to_string();
            let values = into.entry(section.clone()).or_default().entry(key).or_default();
            match k.chars().next() {
                Some('+' | '.') => values.push(v),
                Some('-') => values.retain(|x| *x != v),
                Some('!') => values.clear(),
                _ => *values = vec![v],
            }
        }
    }
}

/// `(Name="X",Value=1.0)` struct text of a config array entry -> its fields.
fn ini_struct(text: &str) -> HashMap<String, String> {
    text.trim().trim_start_matches('(').trim_end_matches(')').split(',').filter_map(|f| f.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches('"').to_string())).collect()
}

/// Sigil charge gates of the balance config (`[/Script/DwarvenRealms.DRBalanceChargeGates]`, new in 27112094).
/// The engine reads the fire ceilings; the other gates belong to effects it does not count (oath extra charges,
/// minions, Unholy Void, Keen Edge, Spark, Deep Echo) and are kept for display.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChargeGates {
    pub oath_extra_charges_per_window: f64,
    pub minion_charges_per_second: f64,
    pub void_charge_min_interval_seconds: f64,
    pub keen_sigil_gap_seconds: f64,
    pub spark_gate_seconds: f64,
    pub deep_echo_gate_seconds: f64,
    /// Fire ceiling of a light sigil, of a heavy one (`HeavySigils`), and per-sigil overrides (`SigilFireCeilings`).
    pub ceiling_light: Option<f64>,
    pub ceiling_heavy: Option<f64>,
    pub heavy: Vec<String>,
    pub ceilings: BTreeMap<String, f64>,
}

/// `[/Script/DwarvenRealms.DRBalanceMastery]` (new in 27229859, CDO 0x38..0x68, static copy 0xa06def8).
/// - Bonus builder 0x513ede0, from Mastery level 1: the stance's damage tag x level x `damage_per_level` (read as
///   Endless damage, INFERRED from the EndlessDescriptionTree text), and for a melee stance flat
///   `Base.Armor` x level x `armour_per_level`.
/// - Cross charge (0x4c45750, 0x4c4f970, 0x4c51dc0): level x `cross_charge_per_level`.
/// - XP (0x51469b0, 0x4ebcbf0): oath levels 1-30, then Mastery level k costs `base_xp + growth_xp x k`, x
///   `step_factor` once more every `step_every` levels from `step_from`.
#[derive(Clone, Debug, Serialize)]
pub struct MasteryBalance {
    pub damage_per_level: f64,
    pub armour_per_level: f64,
    pub cross_charge_per_level: f64,
    pub base_xp: f64,
    pub growth_xp: f64,
    pub step_from: i64,
    pub step_every: i64,
    pub step_factor: f64,
}

impl Default for MasteryBalance {
    fn default() -> Self {
        MasteryBalance {
            damage_per_level: 0.0025,
            armour_per_level: 0.125,
            cross_charge_per_level: 0.000625,
            base_xp: 800.0,
            growth_xp: 0.5,
            step_from: 5000,
            step_every: 1000,
            step_factor: 1.5,
        }
    }
}

/// Oath levels before Mastery.
pub const OATH_LEVELS: i64 = 30;

impl MasteryBalance {
    /// Total stance XP to reach oath level `l` (1-30, 0x51469b0 without its Mastery part).
    pub fn oath_xp(l: i64) -> f64 {
        let m = l.clamp(0, OATH_LEVELS) as f64;
        let a = (m - 5.0).max(0.0);
        250.0 * m + 25.0 * m * (m + 1.0) + 100.0 * a * (a + 1.0)
    }

    /// XP of Mastery level `k` alone (k >= 1).
    pub fn level_xp(&self, k: i64) -> f64 {
        let steps = if k >= self.step_from { (k - self.step_from) / self.step_every + 1 } else { 0 };
        (self.base_xp + self.growth_xp * k as f64) * self.step_factor.powi(steps.min(i32::MAX as i64) as i32)
    }

    /// Mastery level reached with `xp` total stance XP (0 before oath level 30).
    pub fn level_from_xp(&self, xp: f64) -> i64 {
        let mut left = xp - Self::oath_xp(OATH_LEVELS);
        let mut k = 0;
        while k < 1_000_000 {
            let c = self.level_xp(k + 1);
            if !(c > 0.0) || left < c {
                break;
            }
            left -= c;
            k += 1;
        }
        k
    }
}

/// `[/Script/DwarvenRealms.DRBalanceSigils]` (new in 27136414): `SigilBaseScale` multiplies a sigil's damage
/// (final = Skill x steps x 2 x SigilBaseScale, 0x4c4c960) and `AttackChargeScale` the charge a weapon attack gives
/// its own sigil (0x4c3f240). The code keeps a value only if it is finite and at least 1 (getters 0x4e81b90,
/// 0x4e6d6d0), else 1.
///
/// Build 27444596 (15 Dec patch, "Sigils now charge by the time an attack takes") drops `AttackChargeScale` for
/// `ChargePerAttackSecond` (double at +0x48, getter 0x4ed5220: kept if finite and above 0, else 1.36): a weapon
/// attack's charge is that x the seconds it takes (0x4c59e20, computed when the loadout is set: the montage up
/// to FinishAbility / (RateScale x (InPlayRate + attack speed when the attack is affected by it)), 1 when that
/// time is not above 0).
/// Code default of `ChargePerAttackSecond` (0x8a60ff8).
pub const CHARGE_PER_ATTACK_SECOND_DEFAULT: f64 = 1.36;

#[derive(Clone, Debug, Default, Serialize)]
pub struct SigilBalance {
    pub base_scale: BTreeMap<String, f64>,
    pub attack_charge_scale: BTreeMap<String, f64>,
    /// `ChargePerAttackSecond` when the build has it (`None` before 27444596: the AttackChargeScale rule).
    pub charge_per_attack_second: Option<f64>,
}

impl SigilBalance {
    fn scale(map: &BTreeMap<String, f64>, row: &str) -> f64 {
        map.get(row).copied().filter(|v| v.is_finite() && *v >= 1.0).unwrap_or(1.0)
    }

    pub fn base_scale(&self, sigil: &str) -> f64 {
        Self::scale(&self.base_scale, sigil)
    }

    pub fn attack_charge_scale(&self, attack: &str) -> f64 {
        Self::scale(&self.attack_charge_scale, attack)
    }

    /// Charge a weapon attack gives its own sigil: `ChargePerAttackSecond` x its seconds (1 when they are not
    /// above 0) on builds that have it, else its `AttackChargeScale`.
    pub fn attack_charge(&self, attack: &str, seconds: f64) -> f64 {
        match self.charge_per_attack_second {
            Some(per_second) if seconds > 0.0 => per_second * seconds,
            Some(_) => 1.0,
            None => self.attack_charge_scale(attack),
        }
    }
}

impl ChargeGates {
    /// Fire ceiling of a sigil (by DT_Sigils row id): its override, else the heavy or light one; `None` when
    /// the config has none (builds before 27112094).
    pub fn ceiling(&self, sigil: &str) -> Option<f64> {
        self.ceilings.get(sigil).copied().or(if self.heavy.iter().any(|h| h == sigil) { self.ceiling_heavy } else { self.ceiling_light })
    }
}

fn load_locres(path: &Path) -> Result<HashMap<(String, String), String>> {
    let d: Json = serde_json::from_str(&fs::read_to_string(path)?)?;
    let mut out = HashMap::new();
    // CUE4Parse serialises FTextLocalizationResource as { namespace: { key: text } }.
    for (ns, entries) in d.as_object().into_iter().flatten() {
        for (k, v) in entries.as_object().into_iter().flatten() {
            if let Some(t) = v.as_str().or(v["LocalizedString"].as_str()) {
                out.insert((ns.clone(), k.clone()), t.to_string());
            }
        }
    }
    Ok(out)
}

impl GameData2 {
    /// Loads `<root>/data/extracted` (FORMAT 4). `lang` is a locres folder name (`en`, `fr`); missing texts
    /// fall back to English, then to the source strings of the tables.
    pub fn load(root: &Path, lang: &str) -> Result<GameData2> {
        let ex = root.join("data/extracted");
        let mut files = Vec::new();
        walk(&ex.join("tables"), &mut files);
        let mut tables: HashMap<String, PathBuf> = HashMap::new();
        for f in files {
            let Some(stem) = f.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            // Two assets of one name: keep the game's own folder over plugin content.
            let game = |p: &Path| p.to_string_lossy().contains("DwarvenRealms");
            match tables.get(&stem) {
                Some(old) if game(old) || !game(&f) => {}
                _ => {
                    tables.insert(stem, f);
                }
            }
        }
        let loc = ex.join("tables/Localization/Game");
        let english = load_locres(&loc.join("en/Game.locres.json")).unwrap_or_default();
        let texts = if lang == "en" { HashMap::new() } else { load_locres(&loc.join(lang).join("Game.locres.json")).unwrap_or_default() };
        let mut config = HashMap::new();
        for f in ["DefaultBalance.ini", "DefaultGame.ini"] {
            if let Ok(t) = fs::read_to_string(ex.join("config").join(f)) {
                parse_ini(&t, &mut config);
            }
        }
        let build = fs::read_to_string(ex.join("BUILD")).map(|s| s.trim().to_string()).unwrap_or_default();
        let mut gd = GameData2 { build, tables, texts, english, config, ..GameData2::empty(root, lang) };
        gd.charge_gates = gd.read_charge_gates();
        gd.sigil_balance = gd.read_sigil_balance();
        gd.mastery = gd.read_mastery();
        gd.load_views()?;
        Ok(gd)
    }

    /// Game data with no table, base attribute or config: for unit tests of the formulas.
    #[cfg(test)]
    /// Empty data with the rules of the builds before 27181205 (stance progression); tests of the later rules
    /// clear `stance_progression`.
    pub fn for_tests() -> GameData2 {
        GameData2 { stance_progression: true, ..GameData2::empty(Path::new(""), "en") }
    }

    fn empty(root: &Path, lang: &str) -> GameData2 {
        GameData2 {
            root: root.to_path_buf(),
            lang: lang.to_string(),
            build: String::new(),
            tables: HashMap::new(),
            texts: HashMap::new(),
            english: HashMap::new(),
            config: HashMap::new(),
            charge_gates: ChargeGates::default(),
            sigil_balance: SigilBalance::default(),
            mastery: None,
            attributes: Vec::new(),
            items: HashMap::new(),
            affixes: Vec::new(),
            modifiers: Vec::new(),
            runes: Vec::new(),
            oathwords: Vec::new(),
            minions: Vec::new(),
            minion_groups: Vec::new(),
            oaths: Vec::new(),
            sigils: Vec::new(),
            attacks: Vec::new(),
            skills: HashMap::new(),
            status_effects: Vec::new(),
            races: Vec::new(),
            hooks: HashMap::new(),
            base_attributes: Vec::new(),
            tree: TreeLayout::default(),
            anims: HashMap::new(),
            sigil_trees: Vec::new(),
            combos: HashMap::new(),
            missing: Vec::new(),
            stance_progression: false,
        }
    }

    /// Path of a table by asset name.
    pub fn table_path(&self, name: &str) -> Option<&Path> {
        self.tables.get(name).map(PathBuf::as_path)
    }

    /// Last level that gives a skill point (DA_Pacing_Season1 `LastSkillPointLevel`); levels past it give one
    /// outer point each (inferred: a level 217 season save spends exactly 200 skill points and 17 outer points).
    /// `None` without an outer tree (older builds: skill points go on past 200).
    pub fn last_skill_point_level(&self) -> Option<i64> {
        if !self.tree.nodes.iter().any(|n| n.outer.is_some()) {
            return None;
        }
        let pacing = self.asset("DA_Pacing_Season1").ok().and_then(|d| d.iter().find_map(|e| e["Properties"]["LastSkillPointLevel"].as_i64()));
        Some(pacing.unwrap_or(A::LAST_SKILL_POINT_LEVEL))
    }

    /// Raw export of an asset (the CUE4Parse array of exports).
    pub fn asset(&self, name: &str) -> Result<Vec<Json>> {
        let p = self.table_path(name).with_context(|| format!("table {name} not extracted"))?;
        serde_json::from_str(&fs::read_to_string(p).with_context(|| p.display().to_string())?).with_context(|| p.display().to_string())
    }

    /// Rows of a data table, field names shortened (`Value_5_<guid>` -> `Value`), in table order.
    pub fn rows(&self, name: &str) -> Result<Vec<(String, Json)>> {
        let d = self.asset(name)?;
        let rows = d.iter().find_map(|e| e["Rows"].as_object()).with_context(|| format!("{name} has no rows"))?;
        Ok(rows.iter().map(|(k, v)| (k.clone(), shorten(v))).collect())
    }

    /// Text of a locres entry in the current language (English when it has none).
    pub fn text(&self, ns: &str, key: &str) -> Option<String> {
        let k = (ns.to_string(), key.to_string());
        match (self.texts.get(&k), self.english.get(&k)) {
            (Some(t), Some(src)) => Some(fix_numbers(t, src, &self.lang)),
            (Some(t), None) => Some(t.clone()),
            (None, src) => src.cloned(),
        }
    }

    /// Localised FText: string-table entry (namespace = table name), locres entry, or its source string.
    pub fn ftext(&self, v: &Json) -> String {
        let key = v["Key"].as_str();
        if let (Some(t), Some(k)) = (v["TableId"].as_str(), key) {
            let table = t.rsplit('.').next().unwrap_or(t);
            if let Some(s) = self.text(table, k) {
                return s;
            }
        }
        if let (Some(ns), Some(k)) = (v["Namespace"].as_str(), key)
            && let Some(s) = self.text(ns, k)
        {
            return s;
        }
        // Tables exported without the namespace: the locres has the key under the table's own namespace or none.
        v["LocalizedString"].as_str().filter(|s| !s.is_empty()).or(v["SourceString"].as_str()).or(v["CultureInvariantString"].as_str()).or(v.as_str()).unwrap_or("").to_string()
    }

    /// Icon of a texture reference, as a path under `data/assets` (v1's form, `asset_path`).
    pub fn icon(&self, v: &Json) -> Option<String> {
        icon_ref(v).map(asset_path)
    }

    /// Values of a config key (`[/Script/DwarvenRealms.<class>] key=`), in file order.
    pub fn config_values(&self, class: &str, key: &str) -> &[String] {
        self.config.get(&format!("/Script/DwarvenRealms.{class}")).and_then(|s| s.get(key)).map(Vec::as_slice).unwrap_or_default()
    }

    /// A numeric config value (the last one of the key).
    pub fn config_f64(&self, class: &str, key: &str) -> Option<f64> {
        self.config_values(class, key).last()?.parse().ok()
    }

    fn read_mastery(&self) -> Option<MasteryBalance> {
        let f = |k: &str| self.config_f64("DRBalanceMastery", k);
        let d = MasteryBalance::default();
        // The section is the marker: without its per-level damage, the build predates the Mastery rework.
        Some(MasteryBalance {
            damage_per_level: f("MasteryDamagePerLevel")?,
            armour_per_level: f("MasteryArmourPerLevel").unwrap_or(d.armour_per_level),
            cross_charge_per_level: f("CrossChargePerMasteryLevel").unwrap_or(d.cross_charge_per_level),
            base_xp: f("MasteryBaseXp").unwrap_or(d.base_xp),
            growth_xp: f("MasteryGrowthXp").unwrap_or(d.growth_xp),
            step_from: f("MasteryStepFrom").map(|v| v as i64).unwrap_or(d.step_from),
            step_every: f("MasteryStepEvery").map(|v| v as i64).unwrap_or(d.step_every).max(1),
            step_factor: f("MasteryStepFactor").unwrap_or(d.step_factor),
        })
    }

    fn read_sigil_balance(&self) -> SigilBalance {
        let rows = |key: &str| -> BTreeMap<String, f64> {
            self.config_values("DRBalanceSigils", key)
                .iter()
                .filter_map(|e| {
                    let e = ini_struct(e);
                    Some((e.get("Row")?.clone(), e.get("Scale")?.parse().ok()?))
                })
                .collect()
        };
        // The getter's floor: a value not finite or not above 0 reads as the code default.
        let charge_per_attack_second = (!self.config_values("DRBalanceSigils", "ChargePerAttackSecond").is_empty())
            .then(|| self.config_f64("DRBalanceSigils", "ChargePerAttackSecond").filter(|v| v.is_finite() && *v > 0.0).unwrap_or(CHARGE_PER_ATTACK_SECOND_DEFAULT));
        SigilBalance { base_scale: rows("SigilBaseScale"), attack_charge_scale: rows("AttackChargeScale"), charge_per_attack_second }
    }

    fn read_charge_gates(&self) -> ChargeGates {
        const C: &str = "DRBalanceChargeGates";
        let f = |k: &str| self.config_f64(C, k).unwrap_or(0.0);
        ChargeGates {
            oath_extra_charges_per_window: f("OathExtraChargesPerWindow"),
            minion_charges_per_second: f("MinionChargesPerSecond"),
            void_charge_min_interval_seconds: f("VoidChargeMinIntervalSeconds"),
            keen_sigil_gap_seconds: f("KeenSigilGapSeconds"),
            spark_gate_seconds: f("SparkGateSeconds"),
            deep_echo_gate_seconds: f("DeepEchoGateSeconds"),
            ceiling_light: self.config_f64(C, "SigilFireCeilingLight"),
            ceiling_heavy: self.config_f64(C, "SigilFireCeilingHeavy"),
            heavy: self.config_values(C, "HeavySigils").to_vec(),
            ceilings: self
                .config_values(C, "SigilFireCeilings")
                .iter()
                .filter_map(|e| {
                    let e = ini_struct(e);
                    Some((e.get("Sigil")?.clone(), e.get("Ceiling")?.parse().ok()?))
                })
                .collect(),
        }
    }

    pub fn attribute(&self, tag: &str) -> Option<&AttrRow> {
        self.attributes.iter().find(|a| a.tag == tag)
    }

    pub fn skill(&self, table: &str, row: &str) -> Option<&SkillRow> {
        self.skills.get(table)?.get(row)
    }

    pub fn oath(&self, id: &str) -> Option<&OathRow> {
        self.oaths.iter().find(|o| o.id == id)
    }

    pub fn sigil(&self, id: &str) -> Option<&SigilRow> {
        self.sigils.iter().find(|s| s.id == id)
    }

    pub fn attack(&self, id: &str) -> Option<&AttackRow> {
        self.attacks.iter().find(|a| a.id == id)
    }

    pub fn status(&self, row: &str) -> Option<&StatusRow> {
        self.status_effects.iter().find(|s| s.row == row)
    }

    /// Rows of a table the engine can work without: a missing or empty table is recorded in `missing`
    /// (a new build can ship tables the mappings cannot read yet).
    fn optional(&mut self, name: &str) -> Vec<(String, Json)> {
        let rows = self.rows(name).unwrap_or_default();
        if rows.is_empty() {
            self.missing.push(name.to_string());
        }
        rows
    }

    fn load_views(&mut self) -> Result<()> {
        for (_, r) in self.optional("DT_Attributes") {
            let deps = r["Dependencies"].as_array().into_iter().flatten().map(|d| (tag_of(&d["GameplayTag"]), d["Value"].as_f64().unwrap_or(0.0))).collect();
            self.attributes.push(AttrRow {
                tag: tag_of(&r["Tag"]),
                name: self.ftext(&r["AttributeName"]),
                desc: self.ftext(&r["Description"]),
                value_type: enum_tail(&r["ValueType"]),
                visible: r["Visible"].as_bool().unwrap_or(false),
                show_as_modifier: r["ShowAsModifier"].as_bool().unwrap_or(false),
                deps,
                digits: r["MinFractionalDigits"].as_i64().unwrap_or(0),
            });
        }
        for (row, r) in self.optional("DT_Items") {
            let tags = strings(&r["ItemTags"]);
            let weapon = tags.iter().any(|t| t.starts_with("EasyRPG.Items.Weapon."));
            let stance = weapon.then(|| tags.iter().find_map(|t| t.strip_prefix("EasyRPG.Items.Stance.").and_then(stance_value))).flatten();
            let slots = (0..SLOT_TAGS.len() as u8)
                .filter(|s| {
                    let t = format!("EasyRPG.Items.Equipment.{}", SLOT_TAGS[*s as usize]);
                    tags.iter().any(|x| *x == t || x.starts_with(&format!("{t}.")))
                })
                .collect();
            let item = ItemRow { name: self.ftext(&r["InGameName"]), icon: self.icon(&r["Icon"]), rarity: rarity_value(r["Rarity"].as_str().unwrap_or("")), stance, slots, tags, row: row.clone() };
            self.items.insert(row, item);
        }
        for (row, r) in self.optional("DT_Base_Item_Attributes") {
            self.affixes.push(AffixRow {
                row,
                tag: tag_of(&r["AttributeTag"]),
                value: r["Value"].as_f64().unwrap_or(0.0),
                per_level: r["AddedValuePerLevel"].as_f64().unwrap_or(0.0),
                rollable: r["CanBeRolledOnItem"].as_bool().unwrap_or(false),
                min_item_level: r["MinRequiredItemLevel"].as_i64().unwrap_or(0),
                icon: self.icon(&r["Icon"]),
            });
        }
        for (_, r) in self.optional("DT_Equipment_Modifiers") {
            let slot = enum_tail(&r["ModifierSlot"]);
            // `E_DR_EquipmentSlot` names that differ from the item tags.
            let slot = match slot.as_str() {
                "Amulet" => "Neck",
                "Bracer" => "Bracers",
                s => s,
            };
            let mut slots: Vec<u8> = SLOT_TAGS.iter().position(|s| *s == slot).map(|i| i as u8).into_iter().collect();
            if slot == "Ring1" {
                slots.push(7);
            }
            self.modifiers.push(ModifierRow { tag: tag_of(&r["ModifierTag"]), slots, in_use: r["InUse"].as_bool().unwrap_or(false), weapon: enum_tail(&r["bCanUseOnWeapon"]) == "OnlyWeapon" });
        }
        for (row, r) in self.optional("DT_Runes") {
            self.runes.push(RuneRow { row, band: enum_tail(&r["Band"]), element: enum_tail(&r["Element"]), ladder: r["Ladder"].as_i64().unwrap_or(0) });
        }
        for (id, r) in self.optional("DT_Oathwords") {
            self.oathwords.push(OathwordRow {
                id,
                slot: enum_tail(&r["Slot"]),
                runes: strings(&r["Runes"]),
                rule: enum_tail(&r["Rule"]),
                name: self.ftext(&r["Name"]),
                rule_text: self.ftext(&r["RuleText"]),
            });
        }
        // Absent before the necromancer oaths: not reported as missing.
        let handle = |v: &Json| v["RowName"].as_str().or(v.as_str()).unwrap_or("None").to_string();
        for (row, r) in self.rows("DT_MinionInfo").unwrap_or_default() {
            let s = &r["MinionStats"];
            self.minions.push(MinionRow {
                row,
                status: handle(&r["StatusEffect"]),
                damage_scale: s["DamageScale"].as_f64().unwrap_or(0.0),
                interval: (s["AttackInterval"]["X"].as_f64().unwrap_or(0.0), s["AttackInterval"]["Y"].as_f64().unwrap_or(0.0)),
            });
        }
        for (attack, r) in self.rows("DT_MinionGroups").unwrap_or_default() {
            let group = |v: &Json| v.as_array().into_iter().flatten().map(|e| (handle(&e["RowHandle"]), e["Amount"].as_i64().unwrap_or(0))).collect::<Vec<_>>();
            self.minion_groups.push(MinionGroupRow { attack, empowered_tag: tag_of(&r["EmpoweredTag"]), group: group(&r["GroupConfig"]), empowered: group(&r["EmpoweredGroupConfig"]) });
        }
        for (id, r) in self.optional("DT_SubclassTrees") {
            let nodes = r["Nodes"].as_array().into_iter().flatten().map(|n| self.oath_node(n)).collect();
            self.oaths.push(OathRow {
                stance: stance_value(r["Stance"].as_str().unwrap_or("")).unwrap_or(0),
                order: r["Order"].as_i64().unwrap_or(0),
                name: self.ftext(&r["DisplayName"]),
                theme: self.ftext(&r["Theme"]),
                fantasy: self.ftext(&r["Fantasy"]),
                icon: self.icon(&r["Icon"]),
                background: self.icon(&r["Background"]),
                basic_attack: opt_name(&r["BasicAttack"]).unwrap_or_default(),
                basic_attack_multiplier: r["BasicAttackMultiplier"].as_f64().unwrap_or(1.0),
                nodes,
                id,
            });
        }
        self.oaths.sort_by_key(|o| (o.stance, o.order));
        for (id, r) in self.optional("DT_PlayerAbilities") {
            let dmg = &r["DmgModifierAttribute"];
            self.sigils.push(SigilRow {
                name: self.ftext(&r["Title"]),
                desc: self.ftext(&r["Description"]),
                element: enum_tail(&r["ElementalType"]),
                damage_tag: tag_of(&dmg["GameplayTag"]),
                damage_mult: dmg["Value"].as_f64().unwrap_or(0.0),
                bonus_tag: tag_of(&r["DmgBonusModifierAttribute"]["GameplayTag"]),
                families: r["Affinities"].as_array().into_iter().flatten().map(|a| tag_of(a).trim_start_matches("EasyRPG.OffhandCategories.").to_string()).collect(),
                modifiers: attr_list(&r["AdditionalModifiers"]).into_iter().map(|(t, _)| t).collect(),
                icon: self.icon(&r["Icon"]),
                id,
            });
        }
        for (id, r) in self.optional("DT_WeaponAttacks") {
            let anim = &r["Animation"];
            self.attacks.push(AttackRow {
                name: self.ftext(&r["AttributeName"]),
                desc: self.ftext(&r["Description"]),
                icon: self.icon(&r["Icon"]),
                stance: stance_value(r["Stance"].as_str().unwrap_or("")).unwrap_or(0),
                primary: enum_tail(&r["Type"]) == "Primary",
                anim: anim["Anim"]["ObjectPath"].as_str().unwrap_or("").to_string(),
                play_rate: anim["InPlayRate"].as_f64().unwrap_or(1.0),
                affected_by_attack_speed: anim["AffectedByAttackSpeed"].as_bool().unwrap_or(true),
                energy: r["RequiredEnergy"].as_f64().unwrap_or(0.0),
                damage_mult: r["DamageMultiplier"].as_f64().unwrap_or(1.0),
                damage_bonus_tag: tag_of(&r["BonusTags"]["DamageBonusTag"]),
                energy_reduction_tag: tag_of(&r["BonusTags"]["EnergyReductionTag"]),
                oath_cast_scale: r["OathCastScale"].as_f64().unwrap_or(1.0),
                id,
            });
        }
        // Build 27181205 removed stance progression (the eight DT_Skills_* tables): when none of them ships, their
        // absence is the build's design, not a gap in the extraction.
        let tables: Vec<_> = SKILL_TABLES.iter().map(|t| (*t, self.rows(t).unwrap_or_default())).collect();
        self.stance_progression = tables[3..].iter().any(|(_, rows)| !rows.is_empty());
        for (i, (table, rows)) in tables.into_iter().enumerate() {
            if rows.is_empty() {
                if i < 3 || self.stance_progression {
                    self.missing.push(table.to_string());
                }
                continue;
            }
            let mut out = BTreeMap::new();
            for (row, r) in rows {
                // One SkillLevels entry: its bonus is per level (elven texts: "for each rank").
                let bonuses = r["SkillLevels"].as_array().and_then(|l| l.first()).map(|l| attr_list(&l["BonusAttributes"])).unwrap_or_default();
                let skill = SkillRow {
                    table: table.to_string(),
                    name: self.ftext(&r["SkillName"]),
                    title: self.ftext(&r["Title"]),
                    desc: self.ftext(&r["Description"]),
                    icon: self.icon(&r["Icon"]),
                    max_level: r["MaxLevel"].as_i64().unwrap_or(1),
                    points: r["RequiredSkillPoints"].as_i64().unwrap_or(1),
                    bonuses,
                    complete: attr_list(&r["CompleteBonuses"]),
                    kind: enum_tail(&r["Kind"]),
                    row: row.clone(),
                };
                out.insert(row, skill);
            }
            self.skills.insert(table.to_string(), out);
        }
        for (row, r) in self.optional("DT_StatusEffects") {
            self.status_effects.push(StatusRow {
                name: self.ftext(&r["AttributeName"]),
                desc: self.ftext(&r["Description"]),
                icon: self.icon(&r["Icon"]),
                max_stack: r["MaxStack"].as_i64().unwrap_or(1),
                duration: r["Duration"].as_f64().unwrap_or(0.0),
                positive: r["IsPositiveEffect"].as_bool().unwrap_or(false),
                attributes: attr_list(&r["CharacterAttributes"]),
                row,
            });
        }
        for (row, r) in self.optional("DT_PlayerRaces") {
            let skills = r["RacialSkills"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| RacialSkill { level: s["RequiredLevel"].as_i64().unwrap_or(0), name: self.ftext(&s["GroupName"]), attributes: attr_list(&s["Attributes"]) })
                .collect();
            // Rows are upper case (ORC), the save's E_DR_CharacterRace names are not (Orc).
            let mut id = row.to_lowercase();
            if let Some(f) = id.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            self.races.push(RaceRow { id, name: self.ftext(&r["PrettyName"]), skills });
        }
        for table in self.tables.keys().filter(|k| k.starts_with("DT_SubClassHooks_")).cloned().collect::<Vec<_>>() {
            for (key, r) in self.optional(&table) {
                let effects = r["Effects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| HookEffectRow {
                        trigger: enum_tail(&e["Trigger"]),
                        attack_rows: strings(&e["AttackRows"]),
                        every: e["Every"].as_i64().unwrap_or(1).max(1),
                        chance: e["Chance"].as_f64().unwrap_or(1.0),
                        verb: enum_tail(&e["Verb"]),
                        damage_scale: e["DamageScale"].as_f64().unwrap_or(0.0),
                        fixed_multiplier: e["FixedMultiplier"].as_f64().unwrap_or(0.0),
                        max_active: e["MaxActive"].as_i64().unwrap_or(0),
                        minion_row: e["MinionRow"]["RowName"].as_str().unwrap_or_default().to_string(),
                        seconds: e["Seconds"].as_f64().unwrap_or(0.0),
                    })
                    .collect();
                self.hooks.insert(key, effects);
            }
        }
        // Absent before build 27112094: not reported as missing.
        for (sigil, r) in self.rows("DT_SigilTrees").unwrap_or_default() {
            let answer = |a: &Json| SigilAnswerRow {
                id: a["ID"].as_str().unwrap_or("").to_string(),
                name: self.ftext(&a["Name"]),
                text: self.ftext(&a["Text"]),
                more: self.ftext(&a["More"]),
                tag: tag_of(&a["Tag"]),
                kit: a["Kit"].as_str().unwrap_or("None").to_string(),
            };
            let questions = r["Questions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|q| SigilQuestionRow {
                    key: q["Key"].as_str().unwrap_or("").to_string(),
                    question: self.ftext(&q["Question"]),
                    rune: q["Rune"].as_str().unwrap_or("None").to_string(),
                    answers: q["Answers"].as_array().into_iter().flatten().map(answer).collect(),
                    leaf: Some(answer(&q["Leaf"])).filter(|l| l.id != "None" && !l.id.is_empty()),
                })
                .collect();
            self.sigil_trees.push(SigilTreeRow { name: self.ftext(&r["DisplayName"]), spirit: self.ftext(&r["Spirit"]), deep_tag: tag_of(&r["DeepTag"]), questions, sigil });
        }
        if let Ok(bp) = self.asset("BP_Character_Player")
            && let Some(c) = bp.iter().find(|e| e["Type"] == "DRAttributesComponent" && e["Properties"]["BaseAttributes"].is_array())
        {
            self.base_attributes = attr_list(&c["Properties"]["BaseAttributes"]);
        }
        self.tree = self.tree_layout().unwrap_or_default();
        if self.tree.nodes.is_empty() {
            self.missing.push("DA_SkillTree".into());
        }
        if self.base_attributes.is_empty() {
            self.missing.push("BP_Character_Player".into());
        }
        let anims = self.root.join("data/extracted/attack_anims.json");
        if let Ok(t) = fs::read_to_string(&anims) {
            let j: Json = serde_json::from_str(&t).with_context(|| anims.display().to_string())?;
            for (k, v) in j.as_object().into_iter().flatten() {
                let timing = AnimTiming {
                    finish: v["finish"].as_f64().unwrap_or(0.0),
                    rate: v["rate"].as_f64().unwrap_or(1.0),
                    cont: v["continue"].as_f64(),
                    next: v["next"].as_str().map(anim_key),
                    next_play_rate: v["next_play_rate"].as_f64().unwrap_or(1.0),
                    next_attack_speed: v["next_attack_speed"].as_bool().unwrap_or(true),
                };
                self.anims.insert(anim_key(k), timing);
            }
        }
        self.combos = self.basic_combos();
        Ok(())
    }

    fn oath_node(&self, n: &Json) -> OathNodeRow {
        let cap = self.ftext(&n["cap"]);
        let effects: Vec<NodeEffectRow> = n["Effects"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| NodeEffectRow { target: enum_tail(&e["Target"]), tag: tag_of(&e["Tag"]), per_rank: e["ValuePerRank"].as_f64().unwrap_or(0.0) })
            .collect();
        // The kind kept its name when the sigil modifier choice became Sigil Insight; the effect tells them apart.
        let mut kind = enum_tail(&n["Kind"]);
        if kind == "Modifier" && !effects.iter().any(|e| e.target == "ChosenModifier") {
            kind = "SigilInsight".into();
        }
        OathNodeRow {
            id: n["ID"].as_str().unwrap_or("").to_string(),
            kind,
            slot: enum_tail(&n["Slot"]),
            row_points: n["RowPoints"].as_i64().unwrap_or(0),
            column: n["Column"].as_i64().unwrap_or(0),
            ranks: n["Ranks"].as_i64().unwrap_or(1),
            free: n["bFree"].as_bool().unwrap_or(false),
            requires: opt_name(&n["Requires"]),
            name: self.ftext(&n["Name"]),
            text: self.ftext(&n["Text"]),
            cap: (!cap.is_empty()).then_some(cap),
            class: enum_tail(&n["Class"]),
            effects,
            attack_options: strings(&n["AttackOptions"]),
            sigil_options: strings(&n["SigilOptions"]),
            icon: self.icon(&n["Icon"]),
        }
    }

    /// Timing of an animation, by any form of its path.
    pub fn anim(&self, path: &str) -> Option<&AnimTiming> {
        self.anims.get(&anim_key(path))
    }

    /// Basic combos: DRPlayerCombatComponent's `FirstAttackAnim<Stance>` (the `E_DR_Stance` name), then each
    /// animation's `next`, until the combo loops.
    fn basic_combos(&self) -> HashMap<u8, Vec<ComboStep>> {
        let mut out = HashMap::new();
        let Ok(bp) = self.asset("BP_Character_Player") else {
            return out;
        };
        let Some(props) = bp.iter().find(|e| e["Type"] == "DRPlayerCombatComponent").map(|e| &e["Properties"]) else {
            return out;
        };
        for (stance, name) in STANCES.iter().enumerate() {
            let start = &props[format!("FirstAttackAnim{name}").as_str()];
            let mut anim = start["Anim"]["ObjectPath"].as_str().map(anim_key);
            let mut play = (start["InPlayRate"].as_f64().unwrap_or(1.0), start["AffectedByAttackSpeed"].as_bool().unwrap_or(true));
            let mut steps: Vec<ComboStep> = Vec::new();
            while let Some(a) = anim.take().filter(|a| !steps.iter().any(|s| s.anim == *a)) {
                let Some(t) = self.anims.get(&a) else { break };
                steps.push(ComboStep { time: t.cont.unwrap_or(t.finish), rate: t.rate, play_rate: play.0, attack_speed: play.1, anim: a });
                play = (t.next_play_rate, t.next_attack_speed);
                anim = t.next.clone();
            }
            if !steps.is_empty() {
                out.insert(stance as u8, steps);
            }
        }
        out
    }

    /// Place of a main tree row in the outer tree; `None` for a core row. The extractor's layout says it; without
    /// it, the row names (`UI_SkillTreeNode_Outer_<Branch>[_<step>]`) do.
    pub fn outer(&self, row: &str) -> Option<OuterPlace> {
        if let Some(n) = self.tree.nodes.iter().find(|n| n.row.as_deref() == Some(row) || n.id == row) {
            if n.outer.is_some() {
                return n.outer.clone();
            }
        }
        let rest = row.strip_prefix("UI_SkillTreeNode_Outer_")?;
        Some(match rest.rsplit_once('_') {
            Some((b, s)) if s.bytes().all(|c| c.is_ascii_digit()) => OuterPlace { branch: format!("UI_SkillTreeNode_Outer_{b}"), step: s.parse().unwrap_or(0), anchor: None },
            _ => OuterPlace { branch: row.to_string(), step: 7, anchor: None },
        })
    }

    /// Main tree layout: the extractor's `skill_tree.json` when it has nodes, else DA_SkillTree (DRTreeData).
    fn tree_layout(&self) -> Result<TreeLayout> {
        let file = self.root.join("data/extracted/skill_tree.json");
        if let Ok(t) = fs::read_to_string(&file) {
            let j: Json = serde_json::from_str(&t).with_context(|| file.display().to_string())?;
            let layout = self.extracted_layout(&j);
            if !layout.nodes.is_empty() {
                return Ok(layout);
            }
        }
        let props = self.asset("DA_SkillTree")?.into_iter().find(|e| e["Properties"]["Nodes"].is_array()).map(|e| e["Properties"].clone()).context("DA_SkillTree without nodes")?;
        let nodes: Vec<TreeLayoutNode> = props["Nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| {
                let id = n["ID"].as_str().unwrap_or("").to_string();
                TreeLayoutNode {
                    kind: enum_tail(&n["Kind"]),
                    x: n["Pos"]["X"].as_f64().unwrap_or(0.0),
                    y: n["Pos"]["Y"].as_f64().unwrap_or(0.0),
                    size: n["Size"]["X"].as_f64().unwrap_or(80.0),
                    icon: self.icon(&n["Icon"]),
                    row: Some(id.clone()),
                    options: Vec::new(),
                    outer: None,
                    id,
                }
            })
            .collect();
        // Links are node indexes.
        let id = |v: &Json| v.as_u64().and_then(|i| nodes.get(i as usize)).map(|n| n.id.clone());
        let links = props["Links"].as_array().into_iter().flatten().filter_map(|l| Some((id(&l["A"])?, id(&l["B"])?))).collect();
        Ok(TreeLayout {
            canvas: (props["CanvasSize"]["X"].as_f64().unwrap_or(8000.0), props["CanvasSize"]["Y"].as_f64().unwrap_or(8000.0)),
            start: props["Start"].as_str().unwrap_or("").to_string(),
            nodes,
            links,
        })
    }

    /// The extractor's layout: nodes `{id, row, kind, x, y, w, h, icon, options: [{row, icon}]}` (top-left corner,
    /// lower-case kinds, icons as asset files), links as id pairs, `canvas: [w, h]`, `start`.
    fn extracted_layout(&self, j: &Json) -> TreeLayout {
        let asset = |v: &Json| v.as_str().filter(|p| !p.is_empty()).map(str::to_string);
        let nodes = j["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| {
                // Same kind names as DRTreeData's EDRTreeNodeKind (`small` -> `Small`).
                let mut kind = n["kind"].as_str().unwrap_or("").to_string();
                if let Some(f) = kind.get_mut(0..1) {
                    f.make_ascii_uppercase();
                }
                TreeLayoutNode {
                    id: n["id"].as_str().unwrap_or("").to_string(),
                    kind,
                    x: n["x"].as_f64().unwrap_or(0.0),
                    y: n["y"].as_f64().unwrap_or(0.0),
                    size: n["w"].as_f64().unwrap_or(80.0),
                    icon: asset(&n["icon"]),
                    row: n["row"].as_str().map(str::to_string),
                    options: n["options"].as_array().into_iter().flatten().filter_map(|o| o["row"].as_str().map(str::to_string)).collect(),
                    outer: (n["tier"].as_str() == Some("outer")).then(|| OuterPlace {
                        branch: n["branch"].as_str().unwrap_or("").to_string(),
                        step: n["step"].as_i64().unwrap_or(0),
                        anchor: n["anchor"].as_str().map(str::to_string),
                    }),
                }
            })
            .collect();
        let links = j["links"].as_array().into_iter().flatten().filter_map(|l| Some((l[0].as_str()?.to_string(), l[1].as_str()?.to_string()))).collect();
        let canvas = &j["canvas"];
        TreeLayout { canvas: (canvas[0].as_f64().unwrap_or(8000.0), canvas[1].as_f64().unwrap_or(8000.0)), start: j["start"].as_str().unwrap_or("").to_string(), nodes, links }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_arrays_and_struct_entries() {
        let mut c = HashMap::new();
        parse_ini(
            "[/Script/DwarvenRealms.DRBalanceChargeGates]\nSigilFireCeilingLight=16.0\nSigilFireCeilingHeavy=2.0\n+HeavySigils=CarnageOfFire\n+HeavySigils=ArcaneSeed\n-HeavySigils=ArcaneSeed\n+SigilFireCeilings=(Sigil=\"CarnageOfFire\",Ceiling=4.0)\n",
            &mut c,
        );
        let mut gd = GameData2::for_tests();
        gd.config = c;
        let g = gd.read_charge_gates();
        assert_eq!(g.heavy, ["CarnageOfFire"]);
        assert_eq!(g.ceiling("CarnageOfFire"), Some(4.0));
        assert_eq!(g.ceiling("ArcaneSeed"), Some(16.0));
        assert_eq!(GameData2::for_tests().charge_gates.ceiling("ArcaneSeed"), None);
    }

    #[test]
    fn a_modifier_node_without_its_choice_effect_is_sigil_insight() {
        let gd = GameData2::for_tests();
        let node = |effects: Json| gd.oath_node(&serde_json::json!({"ID": "qmod", "Kind": "EDRSubclassNodeKind::Modifier", "Ranks": 3, "Effects": effects}));
        let chosen = serde_json::json!([{"Target": "EDRNodeEffectTarget::ChosenModifier", "Tag": {"TagName": "None"}, "ValuePerRank": 1.0}]);
        assert_eq!(node(chosen).kind, "Modifier");
        assert_eq!(node(serde_json::json!([])).kind, "SigilInsight");
    }

    #[test]
    fn mastery_level_from_stance_xp() {
        let m = MasteryBalance::default();
        assert_eq!(MasteryBalance::oath_xp(1), 300.0);
        assert_eq!(MasteryBalance::oath_xp(30), 95750.0);
        assert_eq!(m.level_from_xp(95749.0), 0);
        assert_eq!(m.level_from_xp(95750.0 + 800.5), 1);
        // 525 levels cost 800 x 525 + 0.25 x 525 x 526 = 489037.5, the 526th 1063.
        assert_eq!(m.level_from_xp(95750.0 + 489037.5), 525);
        assert_eq!(m.level_from_xp(95750.0 + 489037.5 + 1062.0), 525);
        // From level 5000 a level costs x1.5.
        assert_eq!(m.level_xp(5000), 3300.0 * 1.5);
        assert_eq!(m.level_xp(6000), 3800.0 * 2.25);
    }

    #[test]
    fn sigil_balance_rows_and_the_code_floor() {
        let mut gd = GameData2::for_tests();
        parse_ini(
            "[/Script/DwarvenRealms.DRBalanceSigils]\n+SigilBaseScale=(Row=\"Vortex\",Scale=4.67)\n+SigilBaseScale=(Row=\"Spark\",Scale=0.5)\n+AttackChargeScale=(Row=\"Fist_GroundPound\",Scale=1.46)\n",
            &mut gd.config,
        );
        let b = gd.read_sigil_balance();
        assert_eq!((b.base_scale("Vortex"), b.base_scale("Spark"), b.base_scale("ArcaneOrb")), (4.67, 1.0, 1.0));
        assert_eq!((b.attack_charge_scale("Fist_GroundPound"), b.attack_charge_scale("Bow_InfusedArrow")), (1.46, 1.0));
        assert_eq!((b.charge_per_attack_second, b.attack_charge("Fist_GroundPound", 2.0)), (None, 1.46));
    }

    #[test]
    fn charge_per_attack_second_scales_the_attack_time() {
        let mut gd = GameData2::for_tests();
        parse_ini("[/Script/DwarvenRealms.DRBalanceSigils]\nChargePerAttackSecond=1.36\n", &mut gd.config);
        let b = gd.read_sigil_balance();
        assert_eq!((b.attack_charge("Bow_InfusedArrow", 2.0), b.attack_charge("Bow_InfusedArrow", 0.0)), (2.72, 1.0));
        let mut gd = GameData2::for_tests();
        parse_ini("[/Script/DwarvenRealms.DRBalanceSigils]\nChargePerAttackSecond=-1\n", &mut gd.config);
        assert_eq!(gd.read_sigil_balance().charge_per_attack_second, Some(CHARGE_PER_ATTACK_SECOND_DEFAULT));
    }
}
