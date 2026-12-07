//! Values and rules the extracted data and the reversed native code do not give. Every one is a named
//! constant here and, when a computation relies on it, a line in `StatsView2.assumptions`, so the UI can
//! show what a figure stands on. References are to `research/patch-27085696/`.

use super::data::GameData2;

/// ApplyLevelHpBonus (rule phase 0 / order 900, 0x4d6edd0, not read): max health added per character level
/// above 1, before MaxHealth%. Fitted on the Cerifera save written by build 27112094 (level 192, 2526.2 health
/// when saved, full like its energy); the same character's level 177 save (2404.6) then comes out 1.9 % low,
/// so the real rule is not linear in the level or changed between the two builds.
///
/// Not capped by level. The level 231 save of the same character (4605.6 health, saved with its 5 s Veil buff up,
/// so outside town) comes out 1.2 % low uncapped and 8.8 % low with a cap at level 200; its level 218 save
/// (2679.0) came out 6.4 % high uncapped. A save made outside town holds the current health, so only a computed
/// max health below the saved value is a sure error, which rules the cap out.
pub const LEVEL_HP_PER_LEVEL: f64 = 5.75;

/// Sigil charge and fire rules are read from the game code (CHARGE-27112094, confirmed; constants in `dps.rs`).
/// Still inferred there: the `bonus` and s30 terms of a trigger's `SigilDamageMultiplier` (taken as 0), the
/// StoredBars product of a gated fire (no loss in steady state), and that sigils other than Carnage of Fire keep
/// their radius whatever triggers them.
pub const SIGIL_RULES_SOURCE: &str = "research/patch-27085696/CHARGE-27112094.md";

/// Paragon monogram (rule 910, 0x4d7bdc0, nominal values from the native tag comments, FORMULES 6, and its
/// DRMonograms text): per Mastery level of a full oath tree, +2 % Endless damage and +10 max health.
pub const PARAGON_ENDLESS_PER_LEVEL: f64 = 0.02;
pub const PARAGON_HP_PER_LEVEL: f64 = 10.0;

/// Weapon attacks (primary, secondary, basic) deal one physical hit per cast to the enemy they target; sigils
/// one hit of their element per fire. Projectile counts and areas are in the actors, not the tables.
pub const HITS_PER_CAST: f64 = 1.0;
pub const HITS_PER_SIGIL: f64 = 1.0;

/// Animation timings when the extraction has no `attack_anims.json`: seconds a weapon attack takes at play rate 1,
/// and seconds per basic swing (the v1 data of build 24115719 gives 0.6-1.6 s and 0.33-0.39 s).
pub const DEFAULT_ATTACK_SECONDS: f64 = 1.0;
pub const DEFAULT_BASIC_SWING_SECONDS: f64 = 0.35;

/// Skill multiplier of sigils (FORMULES 8): S28 is unknown (0 here); S38 is taken as Scholar's Insight, which the
/// sigil hit steps name next to Sigil Damage ("Base Sigil Damage and Scholar's Insight", SIGILS-OATHS 1.2).
pub const SIGIL_S28: f64 = 0.0;

/// GetBossDamageMultiplier (0x4e13220, not read): elites and bosses take x (1 + Boss%) and Endless.Boss joins the
/// Endless group: (1 + Boss%) x (1 + Endless + Endless.Boss) / (1 + Endless) (FORMULES 7).
pub const BOSS_FORM: &str = "boss: (1 + Boss%) x (1 + Endless + Endless.Boss) / (1 + Endless)";

/// Armor reduction uses the character's level as "Niveau" (FORMULES 9: the attacker's or the zone's level is as likely).
pub const ARMOR_LEVEL_IS_CHARACTER: bool = true;

/// Rupture cards: the per-level bonus of DT_RuptureCards counts once per copy held; the set bonus needs MaxLevel copies.
/// Cards whose effect is native (no attribute in the table) use the value of their text, as separate multipliers.
pub const CARD_EDGE_DAMAGE: f64 = 0.12; // C-EDGE "+12% damage", per copy
pub const CARD_CRUEL_CRIT: f64 = 0.06; // C-CRUEL "critical hits deal 6% more", per copy
pub const CARD_CRUEL_SET_BOSS: f64 = 0.25; // C-CRUEL x4 "another 25% more against elites and bosses"
pub const CARD_KEEN_SET_CRIT: f64 = 0.10; // C-KEEN x4 "your critical hits deal 10% more"
pub const CARD_ATTUNE_ELEMENT: f64 = 0.15; // C-ATTUNE "+15% damage to hits of your highest-level sigil's element", per copy
pub const CARD_MARK_DAMAGE: f64 = 0.10; // M-DMG "+10% damage", per mark
pub const CARD_MARK_CRIT: f64 = 0.06; // M-CRIT "critical hits deal 6% more", per mark
pub const CARD_DICE_AVERAGE: f64 = 0.525; // L-DICE: +15 % per point of a d6, average roll 3.5
pub const CARD_TIDE_AVERAGE: f64 = 1.5 * 8.0 / 30.0; // L-TIDE: +150 % for 8 s every 30 s
pub const CARD_ECHO_AVERAGE: f64 = 0.2; // L-ECHO: every 5th attack or sigil deals its damage twice
pub const CARD_FULLHOUSE_PER_CARD: f64 = 0.03; // L-FULLHOUSE: +3 % per different Common/Rare card, completed counts twice
pub const CARD_PREY_BOSS: f64 = 0.25; // R-PREY: the prey (first elite or boss hit) takes +25 %

/// Effects of `EDRNodeEffectTarget::SigilsDamage` oath nodes (`focus`) add to SigilDamage%.
pub const SIGILS_DAMAGE_TAG: &str = "EasyRPG.Attributes.SigilDamage%";

/// Whetstone (rule phase 2 / 95, 0x4d7fea0, not read): "+3% critical damage for each 1% critical chance, up to
/// 100%", once per copy of the monogram.
pub const WHETSTONE_PER_CRIT: f64 = 3.0;

/// Scholar's Insight (rule 180): +1 % damage per full 10 points of the highest characteristic, once.
pub const SCHOLAR_POINTS: f64 = 10.0;
pub const SCHOLAR_DAMAGE: f64 = 0.01;

/// Cap of the energy regeneration before build 27181205 (SetOverridesAndMaxCapAttributes, FORMULES 10); the
/// 27181205 code no longer has it (NATIVE-27181205 2.5).
pub const ENERGY_REGEN_CAP: f64 = 30.0;

/// Steel Guard (build 27181205, rule 0/1090 at 0x4dd3a60, by stance): "+10% damage reduction while you wield a
/// sword, spear, axe, maul or scythe" (Buff_SteelGuard). Taken as always on in those stances (`E_DR_Stance`).
pub const STEEL_GUARD_DAMAGE_REDUCTION: f64 = 0.1;
pub const STEEL_GUARD_STANCES: [u8; 5] = [1, 3, 4, 5, 8];

/// Distance bonuses (0x4c76480 / 0x4c76040, NATIVE-27181205 2.2): + 0.5 x tag to a hit's DamageMultiplier when
/// it lands within 5 m (Near) or past 6 m. The monogram gives the tag 1; the tree's `_TextTag` 0.5 feeds it x2.
pub const DISTANCE_DAMAGE_MULT: f64 = 0.5;
pub const DISTANCE_NEAR_TAG: &str = "EasyRPG.Items.Modifiers.DistanceProcsDamage_Near";
pub const DISTANCE_FAR_TAG: &str = "EasyRPG.Items.Modifiers.DistanceProcsDamage";

/// Lines of the always-on assumptions, in the order the UI shows them.
pub fn base_lines(gd: &GameData2) -> Vec<String> {
    let mut lines = vec![
        format!("Level health bonus: +{LEVEL_HP_PER_LEVEL} max health per level above 1 (ApplyLevelHpBonus not read; fitted on the Cerifera saves)"),
        format!(
            "Sigil charge and fires from the game code ({SIGIL_RULES_SOURCE}): a cast charges once (basic swing 0.5 to each sigil, attack 1 x AttackChargeScale to its own and 0.01 x Mastery to the other); a full bar fires on the next charging cast, keeping the overflow; charges needed per sigil (default 5); fire ceiling = fires per 2 s"
        ),
        "Sigil fire damage by trigger: + (attack DamageMultiplier - 1) inside Skill for an attack, 0 for a basic swing; the trigger's bonus and s30 terms are not traced (0), nor the stored-bars product of a gated fire".into(),
        "Sigil charge gates not counted: oath extra charges (2 per 1 s window), minions (0.5 s), Unholy Void (0.5 s; its hits charge 0.5 x VoidChargeShare, 0.25 by default, from build 27181205), Keen (1 s), Spark (1 s), Deep Echo (4 s), RapidRite and Wide Reach (x0.8 charges needed), Devotion Pact, the Overcrit oathword (crit chance past 100 % adds charge)".into(),
        "Sigil tree kits from the save's answers (rank = times the answer is listed, inferred): QuickFire x(1 - min(0.06 + 0.03 (r - 1), 0.12)) charges needed; StoredFire x2 charges needed and fires x2 x (1 + 0.08 (r - 1)), the second stored fire inferred from its text".into(),
        "Sigil fire steps not counted: upgrades past the limit, great fire (x1.5 near), dash, twin, third and hurt fires, Echo cards; the x0.6 term added to a player hit's DamageMultiplier (0x4e6d5d0) is not traced".into(),
        "Charge speed counts up to +100 %; the excess becomes sigil damage (FORMULES 8)".into(),
        format!("Sigil skill multiplier: S28 = {SIGIL_S28}, S38 = Scholar's Insight; final x2 x SigilBaseScale as in the code"),
        "One hit per weapon attack cast and per sigil fire (projectiles and areas not counted)".into(),
        "Weapon attacks deal physical damage; spread averages to 1".into(),
        "Rotation: the mix of primary, secondary and basic swings, and of which of them fires each sigil, that deals the most damage within the energy regeneration".into(),
        "Weapon attack hit as in SetupAttack (NATIVE-27181205 3): player hit x DamageMultiplier x (DamageMultiplier + distance terms) x OathCastScale x Heavy Hand Pact (secondary), the multiplier counted twice as in the code; the caller's bonus, s30 and DamageMultiplierScale are taken as 0, 0 and 1; sigil damage, charge, energy and cast time do not use OathCastScale".into(),
        "Heavy Hand Pact: only its x1.4 secondary damage is counted (its name says double energy, not traced)".into(),
        "Capstone hooks count their spawned attack from DT_SubClassHooks (FixedMultiplier x the player's hit, or DamageScale x the attack's hit); the % of a hit quoted by the 27181205 texts is not read, the hook rows did not change".into(),
        "Sigil Insight oath nodes (build 27181205) add points to a sigil's tree: only the answers the save holds count (their tags), the ranks buy nothing by themselves".into(),
        BOSS_FORM.into(),
        format!("Armor reduction uses the character's level{}", if ARMOR_LEVEL_IS_CHARACTER { "" } else { " (zone)" }),
        "Card bonuses count once per copy; native card effects use their text values as separate multipliers".into(),
        "Conditional effects (health thresholds, kill streaks, positioning, Rare cards) are not counted".into(),
        "Rune words and oathwords are not counted (their pair-to-line table is in the exe)".into(),
        "Oath focus nodes (SigilsDamage) add to Sigil Damage %".into(),
        "The Forging: worn items' Forged amounts (save ForgedStat, ForgedAmount taken as a fraction); attack hit x (1 + AttackDamage) and critical hits x (1 + CriticalDamage) as in the code; sigil hits x (1 + SigilDamage), boss hits x (1 + BossDamage), max health and armor x (1 + it) inferred from the tag texts".into(),
        "Distance bonuses (DistanceProcsDamage near / far) count only under the matching Situation distance: + 0.5 x tag to the hit's DamageMultiplier and to the SigilDamageMultiplier of the fire it triggers".into(),
        "Items' RuneFeed (runes feed the primary or secondary sigil, build 27181205) is not read".into(),
    ];
    if !gd.stance_progression {
        lines.push(format!(
            "Build without stance progression (27181205): energy regeneration uncapped; Steel Guard +{:.0} % damage reduction with a sword, spear, axe, maul or scythe, taken as always on",
            STEEL_GUARD_DAMAGE_REDUCTION * 100.0
        ));
    }
    lines
}
