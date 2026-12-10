//! The native attribute pipeline of build 27085696 (`FDRAttributeCalculator`, FORMULES.md 2-10): every source is
//! summed per tag, then the rules run in (phase, order). Rule names and RVAs are those of FORMULES.md.

use std::collections::BTreeMap;

use serde::Serialize;

use super::assumptions as A;
use super::data::GameData2;

pub(super) const CHAR: &str = "EasyRPG.Attributes.Characteristics.";
pub(super) const MAX_HEALTH: &str = "EasyRPG.Attributes.Base.MaxHealth";
pub(super) const MAX_HEALTH_PCT: &str = "EasyRPG.Attributes.Base.MaxHealth%";
/// Draw Life's Life stacks (Buff_Life, native): the planner's own tag, a factor of its own on max health
/// (inferred: added to the MaxHealth% sum, the Atlantia save's current health would be above its max).
pub(super) const LIFE_STACKS_PCT: &str = "Planner.DrawLife.MaxHealth%";
const HEALTH_REGEN: &str = "EasyRPG.Attributes.Base.HealthRegeneration";
const HEALTH_REGEN_PCT: &str = "EasyRPG.Attributes.Base.HealthRegeneration%";
const MAX_ENERGY: &str = "EasyRPG.Attributes.Base.MaxEnergy";
const ENERGY_REGEN: &str = "EasyRPG.Attributes.Base.EnergyRegeneration";
const ENERGY_REGEN_PCT: &str = "EasyRPG.Attributes.Base.EnergyRegeneration%";
const DAMAGE: &str = "EasyRPG.Attributes.Base.Damage";
const DAMAGE_PCT: &str = "EasyRPG.Attributes.Base.Damage%";
const ATTACK_PCT: &str = "EasyRPG.Attributes.DamageSystem.Damage.Attack%";
const BOSS_PCT: &str = "EasyRPG.Attributes.DamageSystem.Damage.Boss%";
const CRIT_CHANCE: &str = "EasyRPG.Attributes.Base.CriticalChance";
const CRIT_DAMAGE: &str = "EasyRPG.Attributes.Base.CriticalDamage";
const ARMOR: &str = "EasyRPG.Attributes.Base.Armor";
const ARMOR_PCT: &str = "EasyRPG.Attributes.Base.Armor%";
const ARMOR_MULT: &str = "EasyRPG.Attributes.Armor.Multiplier";
const DAMAGE_MULT: &str = "EasyRPG.Attributes.Damage.Multiplier";
const CRIT_DAMAGE_MULT: &str = "EasyRPG.Attributes.CriticalDamage.Multiplier";
const DAMAGE_REDUCTION: &str = "EasyRPG.Attributes.Base.DamageReduction%";
const ATTACK_SPEED: &str = "EasyRPG.Attributes.Base.AttackSpeed";
const RECOVERY_LIMIT: &str = "EasyRPG.Attributes.Base.RecoveryLimit";
const SIGIL_CRIT_CHANCE: &str = "EasyRPG.Attributes.SigilCriticalChance%";
const SIGIL_CRIT_DAMAGE: &str = "EasyRPG.Attributes.SigilCriticalDamage%";
const SIGIL_DAMAGE: &str = "EasyRPG.Attributes.SigilDamage%";
const SIGIL_CHARGE_SPEED: &str = "EasyRPG.Attributes.SigilChargeSpeed%";
const ENDLESS_DAMAGE: &str = "EasyRPG.Attributes.Endless.Damage";
const ENDLESS_ATTACK: &str = "EasyRPG.Attributes.Endless.Attack";
const ENDLESS_BOSS: &str = "EasyRPG.Attributes.Endless.Boss";
const ENDLESS_SIGIL: &str = "EasyRPG.Attributes.Endless.Sigil";
const ENDLESS_SIGIL_CRIT: &str = "EasyRPG.Attributes.Endless.SigilCrit";
const ENDLESS_MAX_HEALTH: &str = "EasyRPG.Attributes.Endless.MaxHealth%";
pub(super) const VIGOR_PCT: &str = "EasyRPG.Attributes.Base.Vigor%";
/// The Forging (`EDRForgedStat`): `Attributes.Forged.<stat>` sums the worn items' Forged amounts.
pub const FORGED: &str = "EasyRPG.Attributes.Forged.";
const FORCE_NO_CRIT: &str = "EasyRPG.Attributes.GlobalModifiers.ForceNoCritChance";
/// Written by rule 180 (DamagePercentForHighestStat); native tag of the ScholarInsight group (FORMULES 6).
pub const SCHOLAR_INSIGHT: &str = "EasyRPG.Attributes.ScholarInsight.Damage%";
pub(super) const MOD: &str = "EasyRPG.Items.Modifiers.";

/// Monograms whose effect the rules above compute; other monograms act in combat code (or through
/// DT_Attributes dependencies).
pub const MODELLED_MONOGRAMS: [&str; 10] = [
    "HighestStatForDamage",
    "DamageBonusAnd51Damage",
    "SteelPact",
    "PatiencePact",
    "BulwarkPact",
    "Whetstone",
    "Paragon",
    "SecondaryBuild.DoubleEnergyMoreDamage",
    "DistanceProcsDamage",
    "DistanceProcsDamage_Near",
];

/// `More.<name>` entries of the DamageGroups rule (0x4d7e790), all of scope "everything".
const MORE_NAMES: [&str; 10] = ["TrophyTaker", "DrawBlood", "PhasingTrance", "PainAmplifier", "Rooted", "UnbrokenFury", "BerserkerFury", "SparkReservoir", "ShroudMaster", "BloodFurnace"];

/// Per-stance tags of UpdateStanceDamage (table at 0x4e64390, FORMULES 5), by `E_DR_Stance` value. The typos
/// (`Critcal`) are the game's.
pub struct StanceTags {
    pub stance: u8,
    /// `StanceMultiplier.<X>` name, also the weapon family the UI shows.
    pub key: &'static str,
    pub damage: &'static str,
    pub crit_chance: &'static str,
    pub crit_damage: &'static str,
    pub attack_speed: &'static str,
}

pub const STANCE_TAGS: [StanceTags; 8] = [
    StanceTags { stance: 0, key: "Fists", damage: "Fists.Damage%", crit_chance: "Fists.CriticalChance%", crit_damage: "Fists.CriticalDamage%", attack_speed: "Fists" },
    StanceTags { stance: 1, key: "Swords", damage: "OneHanded%", crit_chance: "OneHandedCritcalChance%", crit_damage: "OneHandCritcalDamage%", attack_speed: "Sword" },
    StanceTags { stance: 3, key: "Spear", damage: "Spear%", crit_chance: "SpearCritcalChance%", crit_damage: "SpearCritcalDamage%", attack_speed: "Spear" },
    StanceTags { stance: 4, key: "Axes", damage: "TwoHanded%", crit_chance: "TwoHandCritcalChance%", crit_damage: "TwoHandCritcalDamage%", attack_speed: "Axe" },
    StanceTags { stance: 5, key: "Mauls", damage: "PoleArm%", crit_chance: "PoleArmCriticalChance%", crit_damage: "PoleArmCriticalDamage%", attack_speed: "Mauls" },
    StanceTags { stance: 6, key: "Archery", damage: "Archery.Damage%", crit_chance: "Archery.CriticalChance%", crit_damage: "Archery.CriticalDamage%", attack_speed: "Archery" },
    StanceTags { stance: 7, key: "Magery", damage: "Magery.Damage%", crit_chance: "Magery.CriticalChance%", crit_damage: "Magery.CriticalDamage%", attack_speed: "Magery" },
    StanceTags { stance: 8, key: "Scythe", damage: "Scythe.Damage%", crit_chance: "Scythe.CriticalChance%", crit_damage: "Scythe.CriticalDamage%", attack_speed: "Scythes" },
];

pub fn stance_tags(stance: u8) -> Option<&'static StanceTags> {
    STANCE_TAGS.iter().find(|s| s.stance == stance)
}

fn dmg_tag(short: &str) -> String {
    format!("EasyRPG.Attributes.DamageSystem.Damage.{short}")
}

pub fn attack_speed_tag(stance: u8) -> Option<String> {
    stance_tags(stance).map(|s| format!("EasyRPG.Attributes.Subclass.{}.AttackSpeed", s.attack_speed))
}

/// Characteristic points to stats (rule AttributePoints 0x4d72510, CONFIRMED): (characteristic, target, per point).
const CHARACTERISTICS: [(&str, &str, f64); 11] = [
    ("Strength", ATTACK_PCT, 0.02),
    ("Strength", ARMOR, 1.0),
    ("Agility", CRIT_DAMAGE, 0.0125),
    ("Agility", CRIT_CHANCE, 0.0014),
    ("Stamina", MAX_HEALTH, 3.0),
    ("Intelligence", MAX_ENERGY, 1.0),
    ("Intelligence", ENERGY_REGEN, 0.05),
    ("Wisdom", BOSS_PCT, 0.005),
    ("Luck", "EasyRPG.Attributes.DamageSystem.Damage.Fire%", 0.01),
    ("Luck", "EasyRPG.Attributes.DamageSystem.Damage.Lightning%", 0.01),
    ("Luck", "EasyRPG.Attributes.DamageSystem.Damage.Arcane%", 0.01),
];

/// Build 27229859 (0x4ddb270, CONFIRMED) changed three of them: (characteristic, target, per point).
const CHARACTERISTICS_27229859: [(&str, &str, f64); 3] = [("Agility", CRIT_DAMAGE, 0.015), ("Stamina", MAX_HEALTH, 5.0), ("Wisdom", BOSS_PCT, 0.01)];

/// The characteristic rule of this build: the 27229859 values when the data has its `DRBalanceMastery`.
fn characteristics(gd: &GameData2) -> Vec<(&'static str, &'static str, f64)> {
    CHARACTERISTICS
        .iter()
        .map(|&(c, t, v)| {
            let new = gd.mastery.is_some().then(|| CHARACTERISTICS_27229859.iter().find(|n| n.0 == c && n.1 == t)).flatten();
            (c, t, new.map(|n| n.2).unwrap_or(v))
        })
        .collect()
}

/// Heart Stoneskin level from the Fossil's damage reduction bar.
pub const STONESKIN_LEVEL: &str = "EasyRPG.Attributes.Heart.StoneskinLevel";

/// The Fossil's bars (27229859, table 0x8a28b30 read by 0x4fcdfd0, CONFIRMED): (bar, attribute it feeds, whether
/// the level counts as is; else the level is a percent). The bars come in with the Fossil's own lines (0x4fdb200).
const FOSSIL_BARS: [(&str, &str, bool); 16] = [
    ("EasyRPG.Attributes.Base.Damage%", "EasyRPG.Attributes.Base.Damage%", false),
    ("EasyRPG.Attributes.Base.Armor%", "EasyRPG.Attributes.Base.Armor%", false),
    ("EasyRPG.Attributes.Base.MaxHealth", "EasyRPG.Attributes.Base.MaxHealth%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Boss%", "EasyRPG.Attributes.DamageSystem.Damage.Boss%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Fire%", "EasyRPG.Attributes.DamageSystem.Damage.Fire%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Lightning%", "EasyRPG.Attributes.DamageSystem.Damage.Lightning%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Arcane%", "EasyRPG.Attributes.DamageSystem.Damage.Arcane%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.OneHanded%", "EasyRPG.Attributes.DamageSystem.Damage.OneHanded%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.TwoHanded%", "EasyRPG.Attributes.DamageSystem.Damage.TwoHanded%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.PoleArm%", "EasyRPG.Attributes.DamageSystem.Damage.PoleArm%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Spear%", "EasyRPG.Attributes.DamageSystem.Damage.Spear%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Archery.Damage%", "EasyRPG.Attributes.DamageSystem.Damage.Archery.Damage%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Magery.Damage%", "EasyRPG.Attributes.DamageSystem.Damage.Magery.Damage%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Fists.Damage%", "EasyRPG.Attributes.DamageSystem.Damage.Fists.Damage%", false),
    ("EasyRPG.Attributes.DamageSystem.Damage.Scythe.Damage%", "EasyRPG.Attributes.DamageSystem.Damage.Scythe.Damage%", false),
    ("EasyRPG.Attributes.Base.DamageReduction%", STONESKIN_LEVEL, true),
];

/// Level of a Fossil bar (0x4fdbf80): the highest n with n (n + 1) / 2 <= XP.
pub fn fossil_level(xp: f64) -> i64 {
    if !(xp > 0.0) {
        return 0;
    }
    let mut n = (((8.0 * xp + 1.0).sqrt() - 1.0) / 2.0).floor().max(0.0) as i64;
    while (n + 1) * (n + 2) / 2 <= xp as i64 {
        n += 1;
    }
    while n > 0 && (n * (n + 1) / 2) as f64 > xp {
        n -= 1;
    }
    n
}

/// What the Fossil's bars add (0x4fcdfd0): each bar's level x 0.01 to its attribute, or the level itself.
pub fn fossil_tags(bars: &[(String, f64)]) -> Vec<(String, f64)> {
    FOSSIL_BARS
        .iter()
        .filter_map(|(bar, out, flat)| {
            let n = fossil_level(bars.iter().filter(|(t, _)| t == bar).map(|(_, x)| *x).sum());
            (n > 0).then(|| (out.to_string(), if *flat { n as f64 } else { n as f64 * 0.01 }))
        })
        .collect()
}

/// Max health from the hero's level (`GetLevelHealthBonus`, 0x50f6c30, CONFIRMED): 2 a level up to 100, then 1,
/// plus 100 for each 6 of the campaign counter (its field +0xc0, read as the best rupture completed: the chapters
/// end every 6 ruptures, `ChapterEndRuptures`), at most 6 times.
pub fn level_health_bonus(level: i64, campaign: i64) -> f64 {
    let lv = if level > 100 { level + 100 } else { 2 * level };
    (lv + 100 * (campaign / 6).clamp(0, 6)) as f64
}

pub const CHARACTERISTIC_NAMES: [&str; 6] = ["Strength", "Agility", "Stamina", "Intelligence", "Wisdom", "Luck"];

/// Inputs of one computation: every source already flattened to (tag, value).
#[derive(Clone, Debug, Default)]
pub struct StatInput {
    pub level: i64,
    pub stance: u8,
    pub tags: Vec<(String, f64)>,
    /// Mastery levels of the active oath when its tree is full (0 otherwise): drives the Paragon monogram.
    /// (From 27229859 the Mastery's own damage and armor come in as the "oath mastery" source tags.)
    pub paragon: i64,
    /// Heart Stoneskin level (rule 3/60).
    pub heart_stoneskin: i64,
    /// Campaign counter of the level health bonus (the best rupture completed).
    pub campaign: i64,
}

/// The groups of DamageGroups (0x4d7a9d0, FORMULES 6) the hit formulas use.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Groups {
    pub flat: f64,
    /// More products: weapon attacks (scope 0 and 2), sigils (scope 0 and 1).
    pub more_attack: f64,
    pub more_sigil: f64,
    pub choice: f64,
    pub attack_pct: f64,
    pub scholar: f64,
    pub fire: f64,
    pub lightning: f64,
    pub arcane: f64,
    pub endless: f64,
    pub endless_boss: f64,
    pub endless_attack: f64,
    pub endless_sigil: f64,
    pub crit_chance: f64,
    pub crit_damage: f64,
    pub sigil_crit_chance: f64,
    /// SigilCritDamage% (the +1.25 base of the group is added in the sigil formula).
    pub sigil_crit_damage: f64,
    pub endless_sigil_crit: f64,
    pub boss: f64,
    /// Forged AttackDamage, SigilDamage, CriticalDamage and BossDamage: each a x (1 + it) group of the hit
    /// (damage groups +0x238..+0x250, NATIVE-27181205 2.4).
    pub forged_attack: f64,
    pub forged_sigil: f64,
    pub forged_crit: f64,
    pub forged_boss: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Derived {
    pub max_health: f64,
    pub health_regen: f64,
    pub recovery_limit: f64,
    pub armor: f64,
    /// Armor / (Armor + 200 + 30 x level), capped at 0.8.
    pub armor_reduction: f64,
    /// DamageReduction% after its 0.5 cap and Heart Stoneskin.
    pub damage_reduction: f64,
    /// Max health over the share of a hit that gets through armor and damage reduction.
    pub effective_health: f64,
    pub max_energy: f64,
    pub energy_regen: f64,
    pub crit_chance: f64,
    /// Crit damage group (CriticalDamage + stance crit damage): a crit deals x (1 + crit_damage).
    pub crit_damage: f64,
    /// Attack speed bonus, clamp(Base + Subclass.<weapon>, 0, 0.8).
    pub attack_speed: f64,
    /// Damage multiplier against elites and bosses for weapon hits.
    pub boss_mult: f64,
    pub sigil_crit_chance: f64,
    /// A sigil crit deals x (2.25 + SigilCritDamage%) (before Endless.SigilCrit).
    pub sigil_crit_damage: f64,
    pub sigil_charge_speed: f64,
    pub sigil_damage: f64,
    pub damage: f64,
    pub more: f64,
    pub choice: f64,
    pub endless: f64,
    pub health: HealthChain,
}

/// How max health is built (phase 2 rules): the flat sum, then each factor in its own product.
#[derive(Clone, Debug, Default, Serialize)]
pub struct HealthChain {
    /// Base, items, tree, Fortitude, level and Paragon: the sum every factor multiplies.
    pub flat: f64,
    /// 1 + the MaxHealth% sum (oath, tree, items).
    pub pct: f64,
    /// 1 + Vigor% (the outer tree's Vigor branch).
    pub vigor: f64,
    /// 1.2 per Bulwark copy.
    pub bulwark: f64,
    pub bulwark_copies: i32,
    /// 1 + Endless.MaxHealth%.
    pub endless: f64,
    /// 1 + Forged MaxHealth.
    pub forged: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Stats2 {
    pub attributes: BTreeMap<String, f64>,
    pub groups: Groups,
    pub derived: Derived,
}

/// Copies of a pact monogram: the game's round-to-nearest (0x4d75700).
fn copies(x: f64) -> i32 {
    (x + 0.5).floor() as i32
}

/// DRBalanceArmor (DefaultBalance.ini, FORMULES 10, CONFIRMED): armor of item lines.
#[derive(Clone, Copy, Debug)]
pub struct ArmorBalance {
    pub line_base: f64,
    pub line_early_per_level: f64,
    pub line_knee_level: f64,
    pub line_per_level: f64,
    pub legendary_per_base: f64,
}

impl ArmorBalance {
    /// The config values, or the exe's fallback (the shipped ini values) when a key is missing.
    pub fn of(gd: &GameData2) -> ArmorBalance {
        let c = |k: &str, d: f64| gd.config_f64("DRBalanceArmor", k).unwrap_or(d);
        ArmorBalance {
            line_base: c("LineBase", 3.0),
            line_early_per_level: c("LineEarlyPerLevel", 1.0),
            line_knee_level: c("LineKneeLevel", 2.0),
            line_per_level: c("LinePerLevel", 5.0),
            legendary_per_base: c("LegendaryPerBase", 0.35),
        }
    }

    /// ArmorLine(L) = LineBase + LineEarlyPerLevel x min(L, K) + LinePerLevel x max(0, L - K) (0x4e40400).
    pub fn line(&self, level: i64) -> f64 {
        let (l, k) = (level.max(0) as f64, self.line_knee_level.max(0.0));
        self.line_base + self.line_early_per_level * l.min(k) + self.line_per_level * (l - k).max(0.0)
    }

    /// LegendaryLine(L) = ArmorLine(L) x LegendaryPerBase (0x4e466d0).
    pub fn legendary_line(&self, level: i64) -> f64 {
        self.line(level) * self.legendary_per_base
    }
}

/// Value of a critical chance line at `level` (0x4f67800): 0.015 + 0.0085 x ln(max(1, level)).
pub fn crit_chance_line(level: i64) -> f64 {
    0.015 + 0.0085 * (level.max(1) as f64).ln()
}

/// Share of a hit armor stops (0x4dd5700): clamp(Armor / (Armor + 200 + 30 x level), 0, 0.8).
pub fn armor_reduction(armor: f64, level: i64) -> f64 {
    (armor / (armor + 200.0 + 30.0 * level as f64)).clamp(0.0, 0.8)
}

pub fn compute(gd: &GameData2, inp: &StatInput) -> Stats2 {
    let mut a: BTreeMap<String, f64> = BTreeMap::new();
    for (t, v) in gd.base_attributes.iter().chain(&inp.tags) {
        *a.entry(t.clone()).or_default() += v;
    }
    let g = |a: &BTreeMap<String, f64>, t: &str| a.get(t).copied().unwrap_or(0.0);
    fn add(a: &mut BTreeMap<String, f64>, t: &str, v: f64) {
        *a.entry(t.to_string()).or_default() += v;
    }
    fn mul(a: &mut BTreeMap<String, f64>, t: &str, f: f64) {
        if let Some(x) = a.get_mut(t) {
            *x *= f;
        }
    }

    // 0/95 AttributePoints.
    for (c, target, per) in characteristics(gd) {
        let points = g(&a, &format!("{CHAR}{c}")).max(0.0);
        add(&mut a, target, per * points);
    }
    // 0/100 AttributeDependencies: each source feeds its targets once, from the values before this rule.
    let snapshot = a.clone();
    for row in gd.attributes.iter().filter(|r| !r.deps.is_empty()) {
        let v = g(&snapshot, &row.tag);
        if v != 0.0 {
            for (target, f) in &row.deps {
                add(&mut a, target, f * v);
            }
        }
    }
    // 0/110 CacheHighestStat, 0/180 DamagePercentForHighestStat (Scholar's Insight).
    let highest = CHARACTERISTIC_NAMES.iter().map(|c| g(&a, &format!("{CHAR}{c}"))).fold(0.0, f64::max);
    if g(&a, &format!("{MOD}HighestStatForDamage")) >= 0.5 {
        add(&mut a, SCHOLAR_INSIGHT, (highest / A::SCHOLAR_POINTS).floor() * A::SCHOLAR_DAMAGE);
    }
    // 0/850 Armor%, 0/860 Armor augmentation, 0/870 EnergyRegeneration%.
    let f = 1.0 + g(&a, ARMOR_PCT);
    mul(&mut a, ARMOR, f);
    let f = 1.0 + g(&a, ARMOR_MULT);
    mul(&mut a, ARMOR, f);
    // ForgedArmor ("armor x (1 + it)"): the rule is registered (0x52bade0) but its place is not traced.
    let f = 1.0 + g(&a, &format!("{FORGED}Armor"));
    mul(&mut a, ARMOR, f);
    let f = 1.0 + g(&a, ENERGY_REGEN_PCT);
    mul(&mut a, ENERGY_REGEN, f);
    // 0/900 ApplyLevelHpBonus (assumed), 0/910 Paragon (nominal values): the helmet monogram's, so only with it
    // ("Once an oath's tree is complete, each of its Mastery levels gives +2% damage and +10 max health").
    // From 27229859 (data with `DRBalanceMastery`) the bonus is the one read in the code; older data keep the fit.
    if gd.mastery.is_some() {
        add(&mut a, MAX_HEALTH, level_health_bonus(inp.level, inp.campaign));
    } else {
        add(&mut a, MAX_HEALTH, A::LEVEL_HP_PER_LEVEL * (inp.level - 1).max(0) as f64);
    }
    if inp.paragon > 0 && g(&a, &format!("{MOD}Paragon")) >= 0.5 {
        add(&mut a, MAX_HEALTH, A::PARAGON_HP_PER_LEVEL * inp.paragon as f64);
        add(&mut a, ENDLESS_DAMAGE, A::PARAGON_ENDLESS_PER_LEVEL * inp.paragon as f64);
    }
    // 0/1090 SteelGuard (build 27181205, 0x4dd3a60 by stance; its value from Buff_SteelGuard's text).
    if !gd.stance_progression && A::STEEL_GUARD_STANCES.contains(&inp.stance) {
        add(&mut a, DAMAGE_REDUCTION, A::STEEL_GUARD_DAMAGE_REDUCTION);
    }
    // 0/1100 SetOverridesAndMaxCapAttributes. Build 27181205 dropped the energy regeneration cap.
    if g(&a, FORCE_NO_CRIT) >= 1.0 {
        a.insert(CRIT_CHANCE.into(), 0.0);
    }
    if g(&a, DAMAGE_REDUCTION) > 0.5 {
        a.insert(DAMAGE_REDUCTION.into(), 0.5);
    }
    if gd.stance_progression && g(&a, ENERGY_REGEN) > A::ENERGY_REGEN_CAP {
        a.insert(ENERGY_REGEN.into(), A::ENERGY_REGEN_CAP);
    }

    // 1/10 Stance (UpdateStanceDamage).
    let st = stance_tags(inp.stance);
    let (mut stance_damage, mut stance_crit_damage) = (0.0, 0.0);
    if let Some(s) = st {
        let v = g(&a, &dmg_tag(s.crit_chance));
        add(&mut a, CRIT_CHANCE, v);
        stance_crit_damage = g(&a, &dmg_tag(s.crit_damage));
        stance_damage = g(&a, &dmg_tag(s.damage)) * (1.0 + g(&a, &format!("EasyRPG.StanceMultiplier.{}", s.key)));
    }

    // 2/70 MaxHealth%, 2/71 Vigor% (build 27181205, 0x4dd1ae0: the outer tree's Vigor branch, "max health x
    // (1 + it), after the max health % sum"), 2/75 BulwarkPact, 2/80 HealthRegeneration%.
    let bulwark_copies = copies(g(&a, &format!("{MOD}BulwarkPact")));
    let health = HealthChain {
        flat: g(&a, MAX_HEALTH),
        pct: 1.0 + g(&a, MAX_HEALTH_PCT),
        vigor: 1.0 + g(&a, VIGOR_PCT),
        bulwark: 1.2f64.powi(bulwark_copies),
        bulwark_copies,
        // Endless.MaxHealth% (Fossil health bar): an Endless bucket, so its own factor.
        endless: 1.0 + g(&a, ENDLESS_MAX_HEALTH),
        // ForgedMaxHealth ("max health x (1 + it)"): registered (0x52bade0), its place not traced.
        forged: 1.0 + g(&a, &format!("{FORGED}MaxHealth")),
    };
    for f in [health.pct, health.vigor, health.bulwark, health.endless, health.forged, 1.0 + g(&a, LIFE_STACKS_PCT)] {
        mul(&mut a, MAX_HEALTH, f);
    }
    let f = 1.0 + g(&a, HEALTH_REGEN_PCT);
    mul(&mut a, HEALTH_REGEN, f);
    // 2/95 Whetstone, 2/96 CritOverflow, 2/97 SigilCritOverflow.
    let whetstone = copies(g(&a, &format!("{MOD}Whetstone")));
    if whetstone > 0 {
        let v = A::WHETSTONE_PER_CRIT * g(&a, CRIT_CHANCE).clamp(0.0, 1.0) * whetstone as f64;
        add(&mut a, CRIT_DAMAGE, v);
    }
    let v = (g(&a, CRIT_CHANCE) - 1.0).max(0.0);
    add(&mut a, CRIT_DAMAGE, v);
    let v = (g(&a, SIGIL_CRIT_CHANCE) - 1.0).max(0.0);
    add(&mut a, SIGIL_CRIT_DAMAGE, v);

    // 3/40 CriticalDamage augmentation.
    let f = 1.0 + g(&a, CRIT_DAMAGE_MULT);
    mul(&mut a, CRIT_DAMAGE, f);
    // 3/45 DamageGroups.
    let mut more_all = 1.0;
    if g(&a, DAMAGE_MULT) != 0.0 {
        more_all *= 1.0 + g(&a, DAMAGE_MULT);
    }
    more_all *= 1.15f64.powi(copies(g(&a, &format!("{MOD}DamageBonusAnd51Damage"))));
    for n in MORE_NAMES {
        let v = g(&a, &format!("EasyRPG.Attributes.More.{n}"));
        if v > 0.0 {
            more_all *= 1.0 + v;
        }
    }
    let groups = Groups {
        flat: g(&a, DAMAGE),
        more_attack: more_all * 1.3f64.powi(copies(g(&a, &format!("{MOD}SteelPact")))),
        more_sigil: more_all * 1.3f64.powi(copies(g(&a, &format!("{MOD}PatiencePact")))),
        choice: g(&a, DAMAGE_PCT) + stance_damage + g(&a, ATTACK_PCT) + g(&a, SCHOLAR_INSIGHT),
        attack_pct: g(&a, ATTACK_PCT),
        scholar: g(&a, SCHOLAR_INSIGHT),
        fire: g(&a, &dmg_tag("Fire%")),
        lightning: g(&a, &dmg_tag("Lightning%")),
        arcane: g(&a, &dmg_tag("Arcane%")),
        endless: g(&a, ENDLESS_DAMAGE) + g(&a, ENDLESS_ATTACK),
        endless_boss: g(&a, ENDLESS_BOSS),
        endless_attack: g(&a, ENDLESS_ATTACK),
        endless_sigil: g(&a, ENDLESS_SIGIL),
        crit_chance: g(&a, CRIT_CHANCE),
        crit_damage: g(&a, CRIT_DAMAGE) + stance_crit_damage,
        sigil_crit_chance: g(&a, SIGIL_CRIT_CHANCE),
        sigil_crit_damage: g(&a, SIGIL_CRIT_DAMAGE),
        endless_sigil_crit: g(&a, ENDLESS_SIGIL_CRIT),
        boss: g(&a, BOSS_PCT),
        forged_attack: g(&a, &format!("{FORGED}AttackDamage")),
        forged_sigil: g(&a, &format!("{FORGED}SigilDamage")),
        forged_crit: g(&a, &format!("{FORGED}CriticalDamage")),
        forged_boss: g(&a, &format!("{FORGED}BossDamage")),
    };
    // 3/50 RecoveryLimit.
    let share = gd.config_f64("DRAttributeSettings", "RecoveryLimitShare").unwrap_or(0.1);
    a.insert(RECOVERY_LIMIT.into(), g(&a, MAX_HEALTH) * share);
    // 3/60 HeartStoneskin.
    let dr = g(&a, DAMAGE_REDUCTION);
    // The level: the Situation's when set, else the Fossil's damage reduction bar.
    let stoneskin = if inp.heart_stoneskin > 0 { inp.heart_stoneskin } else { g(&a, STONESKIN_LEVEL) as i64 };
    if stoneskin > 0 && dr < 0.5 {
        a.insert(DAMAGE_REDUCTION.into(), 0.5 - 0.995f64.powi(stoneskin.min(i32::MAX as i64) as i32) * (0.5 - dr));
    }

    let armor = g(&a, ARMOR);
    let armor_red = armor_reduction(armor, inp.level);
    let dr = g(&a, DAMAGE_REDUCTION).clamp(0.0, 0.5);
    let through = (1.0 - armor_red) * (1.0 - dr);
    let speed = g(&a, ATTACK_SPEED) + attack_speed_tag(inp.stance).map(|t| g(&a, &t)).unwrap_or(0.0);
    let derived = Derived {
        max_health: g(&a, MAX_HEALTH),
        health_regen: g(&a, HEALTH_REGEN),
        recovery_limit: g(&a, RECOVERY_LIMIT),
        armor,
        armor_reduction: armor_red,
        damage_reduction: dr,
        effective_health: g(&a, MAX_HEALTH) / through.max(1e-9),
        max_energy: g(&a, MAX_ENERGY),
        energy_regen: g(&a, ENERGY_REGEN),
        crit_chance: groups.crit_chance.clamp(0.0, 1.0),
        crit_damage: groups.crit_damage,
        attack_speed: speed.clamp(0.0, 0.8),
        boss_mult: (1.0 + groups.boss) * (1.0 + groups.endless + groups.endless_boss) / (1.0 + groups.endless) * (1.0 + groups.forged_boss),
        sigil_crit_chance: groups.sigil_crit_chance.clamp(0.0, 1.0),
        sigil_crit_damage: 2.25 + groups.sigil_crit_damage,
        sigil_charge_speed: g(&a, SIGIL_CHARGE_SPEED),
        sigil_damage: g(&a, SIGIL_DAMAGE),
        damage: groups.flat,
        more: groups.more_attack,
        choice: groups.choice,
        endless: groups.endless,
        health,
    };
    Stats2 { attributes: a, groups, derived }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: ArmorBalance = ArmorBalance { line_base: 3.0, line_early_per_level: 1.0, line_knee_level: 2.0, line_per_level: 5.0, legendary_per_base: 0.35 };

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * b.abs().max(1.0)
    }

    fn run(tags: &[(&str, f64)]) -> Stats2 {
        let gd = GameData2::for_tests();
        let inp = StatInput { level: 1, stance: 4, tags: tags.iter().map(|(t, v)| (t.to_string(), *v)).collect(), paragon: 0, heart_stoneskin: 0, campaign: 0 };
        compute(&gd, &inp)
    }

    #[test]
    fn armor_line_matches_formules_and_flawless_items() {
        // FORMULES 10: L=1: 4, L=2: 5, L=10: 45, L=50: 245.
        for (l, v) in [(1, 4.0), (2, 5.0), (10, 45.0), (50, 245.0), (0, 3.0)] {
            assert!(approx(SHIPPED.line(l), v), "ArmorLine({l})");
        }
        // Flawless armor lines of the Cerifera save are 2 x ArmorLine(tier).
        for (tier, armor) in [(12, 110.0), (25, 240.0), (28, 270.0), (24, 230.0)] {
            assert!(approx(2.0 * SHIPPED.line(tier), armor), "tier {tier}");
        }
        assert!(approx(SHIPPED.legendary_line(10), 45.0 * 0.35));
    }

    #[test]
    fn characteristics_convert_per_point() {
        let c = |n: &str, v: f64| (format!("{CHAR}{n}"), v);
        let tags: Vec<(String, f64)> = vec![c("Strength", 10.0), c("Agility", 20.0), c("Stamina", 30.0), c("Intelligence", 40.0), c("Wisdom", 50.0), c("Luck", 60.0)];
        let gd = GameData2::for_tests();
        let st = compute(&gd, &StatInput { level: 1, stance: 99, tags, paragon: 0, heart_stoneskin: 0, campaign: 0 });
        let g = |t: &str| st.attributes.get(t).copied().unwrap_or(0.0);
        assert!(approx(g(ATTACK_PCT), 0.2));
        assert!(approx(g(ARMOR), 10.0));
        assert!(approx(g(CRIT_DAMAGE), 0.25));
        assert!(approx(st.groups.crit_chance, 0.028));
        assert!(approx(g(MAX_HEALTH), 90.0));
        assert!(approx(g(MAX_ENERGY), 40.0));
        assert!(approx(g(ENERGY_REGEN), 2.0));
        assert!(approx(g(BOSS_PCT), 0.25));
        assert!(approx(st.groups.fire, 0.6) && approx(st.groups.lightning, 0.6) && approx(st.groups.arcane, 0.6));
        // Negative points count as 0.
        let st = run(&[(&format!("{CHAR}Stamina"), -5.0)]);
        assert!(approx(st.derived.max_health, 0.0));
    }

    #[test]
    fn caps_and_overflows() {
        let st = run(&[(DAMAGE_REDUCTION, 0.7), (ENERGY_REGEN, 40.0), (CRIT_CHANCE, 1.3), (CRIT_DAMAGE, 1.0), (SIGIL_CRIT_CHANCE, 1.5)]);
        assert!(approx(st.derived.damage_reduction, 0.5));
        assert!(approx(st.derived.energy_regen, 30.0));
        // CritOverflow: +0.3 crit damage.
        assert!(approx(st.groups.crit_damage, 1.3));
        assert!(approx(st.derived.crit_chance, 1.0));
        assert!(approx(st.groups.sigil_crit_damage, 0.5));
        let st = run(&[(CRIT_CHANCE, 0.5), (FORCE_NO_CRIT, 1.0)]);
        assert_eq!(st.groups.crit_chance, 0.0);
    }

    #[test]
    fn build_27181205_rules() {
        // No stance progression: no energy regeneration cap, and Steel Guard in the melee stances only.
        let mut gd = GameData2::for_tests();
        gd.stance_progression = false;
        let tags = vec![(ENERGY_REGEN.to_string(), 40.0), (DAMAGE_REDUCTION.to_string(), 0.1)];
        let at = |stance| compute(&gd, &StatInput { level: 1, stance, tags: tags.clone(), paragon: 0, heart_stoneskin: 0, campaign: 0 }).derived;
        assert!(approx(at(4).energy_regen, 40.0));
        assert!(approx(at(4).damage_reduction, 0.2));
        assert!(approx(at(6).damage_reduction, 0.1));
        // The Forging: armor and max health x (1 + it), boss x (1 + Forged BossDamage).
        let st = run(&[(ARMOR, 100.0), (MAX_HEALTH, 100.0), (&format!("{FORGED}Armor"), 0.5), (&format!("{FORGED}MaxHealth"), 0.2), (&format!("{FORGED}BossDamage"), 0.1)]);
        assert!(approx(st.derived.armor, 150.0));
        assert!(approx(st.derived.max_health, 120.0));
        assert!(approx(st.derived.boss_mult, 1.1));
    }

    #[test]
    fn percent_rules_apply_after_flat_sources() {
        // Strength's flat armor is in before Armor% and the augmentation.
        let st = run(&[(&format!("{CHAR}Strength"), 100.0), (ARMOR, 100.0), (ARMOR_PCT, 0.5), (ARMOR_MULT, 0.1)]);
        assert!(approx(st.derived.armor, 200.0 * 1.5 * 1.1));
        let st = run(&[(MAX_HEALTH, 100.0), (MAX_HEALTH_PCT, 0.5), (&format!("{MOD}BulwarkPact"), 1.0)]);
        assert!(approx(st.derived.max_health, 150.0 * 1.2));
        assert!(approx(st.derived.recovery_limit, 18.0));
        // Vigor multiplies the health every other bonus made, Endless included.
        let st = run(&[(MAX_HEALTH, 100.0), (MAX_HEALTH_PCT, 0.5), (ENDLESS_MAX_HEALTH, 0.2), (VIGOR_PCT, 0.1)]);
        assert!(approx(st.derived.max_health, 150.0 * 1.2 * 1.1));
    }

    #[test]
    fn paragon_needs_its_monogram() {
        let gd = GameData2::for_tests();
        let with = |tags: Vec<(String, f64)>| compute(&gd, &StatInput { level: 1, stance: 4, tags, paragon: 5, heart_stoneskin: 0, campaign: 0 }).derived.max_health;
        assert!(approx(with(vec![(MAX_HEALTH.into(), 100.0)]), 100.0));
        assert!(approx(with(vec![(MAX_HEALTH.into(), 100.0), (format!("{MOD}Paragon"), 1.0)]), 100.0 + 5.0 * A::PARAGON_HP_PER_LEVEL));
    }

    #[test]
    fn fossil_bars_and_level_health() {
        assert_eq!(fossil_level(0.0), 0);
        assert_eq!(fossil_level(1.0), 1);
        assert_eq!(fossil_level(2.9), 1);
        assert_eq!(fossil_level(3.0), 2);
        // The season save of 8 Dec: max health bar 3248 XP -> +80 %, damage reduction 11190 XP -> Stoneskin 149.
        assert_eq!(fossil_level(3248.0), 80);
        let t = fossil_tags(&[("EasyRPG.Attributes.Base.MaxHealth".into(), 3248.0), ("EasyRPG.Attributes.Base.DamageReduction%".into(), 11190.0)]);
        assert_eq!(t, vec![(MAX_HEALTH_PCT.to_string(), 0.8), (STONESKIN_LEVEL.to_string(), 149.0)]);
        assert_eq!(level_health_bonus(50, 0), 100.0);
        assert_eq!(level_health_bonus(446, 134), 1146.0);
        assert_eq!(level_health_bonus(446, 11), 646.0);
    }

    #[test]
    fn stance_damage_and_heart_stoneskin() {
        let st = run(&[(&dmg_tag("TwoHanded%"), 0.5), ("EasyRPG.StanceMultiplier.Axes", 0.1), (&dmg_tag("TwoHandCritcalDamage%"), 0.2), (&dmg_tag("TwoHandCritcalChance%"), 0.05)]);
        assert!(approx(st.groups.choice, 0.55));
        assert!(approx(st.groups.crit_damage, 0.2));
        assert!(approx(st.groups.crit_chance, 0.05));
        let gd = GameData2::for_tests();
        let st = compute(&gd, &StatInput { level: 1, stance: 4, tags: vec![(DAMAGE_REDUCTION.into(), 0.1)], paragon: 0, heart_stoneskin: 100, campaign: 0 });
        assert!(approx(st.derived.damage_reduction, 0.5 - 0.995f64.powi(100) * 0.4));
    }

    #[test]
    fn armor_reduction_formula_and_cap() {
        // 1000 armor at level 100: 1000 / (1000 + 200 + 3000).
        assert!((armor_reduction(1000.0, 100) - 1000.0 / 4200.0).abs() < 1e-12);
        assert_eq!(armor_reduction(1e9, 1), 0.8);
        assert_eq!(armor_reduction(0.0, 50), 0.0);
    }

    #[test]
    fn crit_chance_line_grows_with_ln_level() {
        assert!((crit_chance_line(1) - 0.015).abs() < 1e-12);
        assert!((crit_chance_line(0) - 0.015).abs() < 1e-12);
        assert!((crit_chance_line(100) - (0.015 + 0.0085 * 100f64.ln())).abs() < 1e-12);
    }

    #[test]
    fn pact_copies_round_to_nearest() {
        assert_eq!(copies(0.0), 0);
        assert_eq!(copies(1.0), 1);
        assert_eq!(copies(1.4), 1);
        assert_eq!(copies(1.6), 2);
    }
}
