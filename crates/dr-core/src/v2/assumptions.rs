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
/// DA_Pacing_Season1 `LastSkillPointLevel` (fallback when the asset is not extracted); one outer point a level past it.
pub const LAST_SKILL_POINT_LEVEL: i64 = 200;
/// Outer tree Vigor branch (build 27181205): Path of Vigor I-VI (+1/+1/+3/+1/+1/+3 %), then Endless Vigor a rank.
pub const VIGOR_PATH: f64 = 0.10;
pub const VIGOR_ENDLESS_PER_RANK: f64 = 0.0025;
/// A large Heart Stone's max health (DT HeartStones: small 25, large 50).
pub const HEARTSTONE_LARGE_HEALTH: f64 = 50.0;
/// Deepened rupture fortune (DT_RuptureFortunes text): "the horde and its elites fight 5 ruptures deeper and hit
/// 25% harder" (subsystem fields +0xdc levels, +0xe0 damage factor, values not read in the code).
pub const DEEPENED_LEVELS: i64 = 5;
pub const DEEPENED_DAMAGE: f64 = 0.25;

/// Weapon attacks (primary, secondary, basic) deal one physical hit per cast to the enemy they target.
/// Projectile counts and areas are in the actors, not the tables. Sigil hits per fire: `combat::volley`.
pub const HITS_PER_CAST: f64 = 1.0;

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

/// Stances without the Mastery armor (27229859, 0x513ede0 skips it when the stance info's byte +0x42 is set):
/// archery and magery, from "Melee/Ranged Mastery" (INFERRED; fists count as melee).
pub const RANGED_STANCES: [u8; 2] = [6, 7];

/// Stoneward (27229859, `GiftStone` text and Buff_Stoneward): a hit over 20 % of max health after armor takes
/// 20 %, then 20 s of recharge (the share from Buff_Stoneward's text, the recharge from the patch note).
pub const STONEWARD_SHARE: f64 = 0.2;
pub const STONEWARD_SECONDS: f64 = 20.0;

/// Distance bonuses (0x4c76480 / 0x4c76040, NATIVE-27181205 2.2): + 0.5 x tag to a hit's DamageMultiplier when
/// it lands within 5 m (Near) or past 6 m. The monogram gives the tag 1; the tree's `_TextTag` 0.5 feeds it x2.
pub const DISTANCE_DAMAGE_MULT: f64 = 0.5;
pub const DISTANCE_NEAR_TAG: &str = "EasyRPG.Items.Modifiers.DistanceProcsDamage_Near";
pub const DISTANCE_FAR_TAG: &str = "EasyRPG.Items.Modifiers.DistanceProcsDamage";

/// Lines of the always-on assumptions, in the order the UI shows them.
pub fn base_lines(gd: &GameData2) -> Vec<String> {
    let mut lines = vec![
        if gd.mastery.is_some() {
            "Level health bonus (GetLevelHealthBonus, read in the code): +2 max health a level up to 100, +1 past it, +100 for each 6 of the campaign counter (read as the best rupture completed, at most +600)".into()
        } else {
            format!("Level health bonus: +{LEVEL_HP_PER_LEVEL} max health per level above 1 (ApplyLevelHpBonus not read; fitted on the Cerifera saves)")
        },
        "The Fossil's bars (save HeartXp): level n = the highest with n (n + 1) / 2 <= XP; +n % to the bar's stat (the max health bar to max health %), the damage reduction bar gives Stoneskin level n; Dragonbond's share of the Fossil's damage is not counted".into(),
        "Fellowship ranks are not in the local save: Vigor and Steadfast come from the Situation".into(),
        format!(
            "Sigil charge and fires from the game code ({SIGIL_RULES_SOURCE}): a cast charges once (basic swing 0.5 to each sigil, attack {} to its own and {} x Mastery of it to the other); a full bar fires on the next charging cast, keeping the overflow; charges needed per sigil (default 5); fire ceiling = fires per 2 s",
            match gd.sigil_balance.charge_per_attack_second {
                Some(c) => format!("{c} x the seconds it takes (ChargePerAttackSecond, 15 December patch: montage to FinishAbility / (RateScale x (play rate + attack speed)); a fast attack charges no more per second than a slow one)"),
                None => "1 x AttackChargeScale".into(),
            },
            gd.mastery.as_ref().map(|m| m.cross_charge_per_level).unwrap_or(0.01)
        ),
        "Sigil fire damage by trigger: + (attack DamageMultiplier - 1) inside Skill for an attack, 0 for a basic swing; the trigger's bonus and s30 terms are not traced (0), nor the stored-bars product of a gated fire".into(),
        "Sigil charge gates not counted: oath extra charges (2 per 1 s window), minions (0.5 s), Unholy Void (0.5 s; its hits charge 0.5 x VoidChargeShare, 0.25 by default, from build 27181205), Keen (1 s), Spark (1 s), Deep Echo (4 s), Wide Reach (x0.8 charges needed), Devotion Pact, the Overcrit oathword (crit chance past 100 % adds charge)".into(),
        "Sigil tree kits from the save's answers (rank = times the answer is listed, inferred): QuickFire x(1 - min(0.06 + 0.03 (r - 1), 0.12)) charges needed; StoredFire x2 charges needed and fires x2 x (1 + 0.08 (r - 1)), the second stored fire inferred from its text".into(),
        "Sigil fire steps not counted: upgrades past the limit, great fire (x1.5 near), dash and hurt fires, Echo cards; the x0.6 term added to a player hit's DamageMultiplier (0x4e6d5d0) is not traced".into(),
        "Hits a sigil fire lands (combat.rs): the DT_SigilTrees defaults (Burning Shield 15, Delusion of Zelkors 2 mages...) and the save's answers with their points (Order entries), read from their texts; answers on kills, dashes, health, elites or position are not counted. Area sigils hit each of the Situation's targets (1 by default)".into(),
        "Necromancer army (combat.rs): each oath attack's DT_MinionGroups group (empowered with its tag), one attack every mean AttackInterval, the player's hit x DamageScale x (1 + SummonMinion.DamageMultiplier) (GetMinionBaseDamage not traced); oath hooks that summon on an attack's end count too (Ossuary: one Skeleton Brute per Echoed Torment cast, 10 s, 4 at most, blows of 30 % of the primary attack's hit from its text, as the 10 December patch made them); minion deaths, Empowered/Frenzy/Ghast buffs, Marrow Burst and Flesh Golem are not counted".into(),
        "Bloodlust and Draw Life worn: full stacks in combat (100, Situation bloodlust_stacks); a Life stack +1.5 % max health as its own factor (inferred); Draw Blood and the Bloodlust tree nodes per stack are not counted".into(),
        "Runelight: the secondary attack x (1 + 7 x 15 %), all 7 runes taken lit; the rune blast is not counted".into(),
        "Oathwords woken by the worn items (DT_Oathwords, runes in order in adjacent sockets, inferred): Rapid Rite (x0.8 charges needed), Thane's Verdict (+crit chance charge a cast), Anvil Cadence (+0.4 charge a cast), Brawler's Due / Steady Aim (+1 charge a cast near / far), Hale Oath (+20 % charge speed at high health) counted; the others listed".into(),
        "Charge speed counts up to +100 %; the excess becomes sigil damage (FORMULES 8)".into(),
        format!("Sigil skill multiplier: S28 = {SIGIL_S28}, S38 = Scholar's Insight; final x2 x SigilBaseScale as in the code"),
        "One hit per weapon attack cast (its projectiles and areas not counted)".into(),
        "Weapon attacks deal physical damage; spread averages to 1".into(),
        "Rotation: the mix of primary, secondary and basic swings, and of which of them fires each sigil, that deals the most damage within the energy regeneration".into(),
        "Weapon attack hit as in SetupAttack (NATIVE-27181205 3): player hit x DamageMultiplier x (DamageMultiplier + distance terms) x OathCastScale x Heavy Hand Pact (secondary), the multiplier counted twice as in the code; the caller's bonus, s30 and DamageMultiplierScale are taken as 0, 0 and 1; sigil damage, charge, energy and cast time do not use OathCastScale".into(),
        "Heavy Hand Pact: only its x1.4 secondary damage is counted (its name says double energy, not traced)".into(),
        "Capstone hooks count their spawned attack from DT_SubClassHooks (FixedMultiplier x the player's hit, or DamageScale x the attack's hit); the % of a hit quoted by the 27181205 texts is not read, the hook rows did not change; from build 27356602 a fixed multiplier is a share of the attack's hit, not the player's; Dark Orbit (11 December patch): 2 motes x 8 touches x 25 % of Discharge's hit per cast, one enemy a touch, 3 orbits at most".into(),
        "Sigil Insight oath nodes (build 27181205) add points to a sigil's tree: only the answers the save holds count (their tags), the ranks buy nothing by themselves".into(),
        BOSS_FORM.into(),
        format!("Armor reduction uses the character's level{}; the rupture limits use the rupture's level, as the game does", if ARMOR_LEVEL_IS_CHARACTER { "" } else { " (zone)" }),
        "Card bonuses count once per copy; native card effects use their text values as separate multipliers".into(),
        "Conditional effects (kill streaks, positioning, Rare cards) are not counted, except Unbroken (R-PRISTINE, +20 % a copy unless the Situation sets low_health), Warlord's Banner (R-BANNER, minions and summon sigils +15 % with 3 minions standing, 2 with all 4), Warband (minions and summon sigils +40 %), Stormheart (crackle uptime from the fire rate, arcs on min(6, targets) enemies, 50 % of the mean sigil hit a ring) and Sigil Surge (R-SURGE, +25 % on the 1 (2 with all 4) attacks or swings after each sigil fire, the share of actions it covers from the rotation's rates)".into(),
        "Rune words (weapon, chest, gloves) from the exe's pair table (0x8a51460): Ancestral/Forgefather runes spell as the nearest Common rune; 2 lines a damage word, 5 another (a lone rune 1 / 2), +1 line per Ancestral and +2 per Forgefather rune; a line = the tag's item line at the item tier (tier as level inferred); Element and Deep words are not counted (oathwords: see their line)".into(),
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
    if let Some(m) = &gd.mastery {
        lines.push(format!(
            "Oath Mastery (27229859): per level +{} Endless damage (the damage tag read as Endless, inferred), +{} flat armor outside archery and magery, {} cross charge; Paragon still needs a full oath tree; the level comes from the save's stance XP unless the Situation sets it",
            m.damage_per_level, m.armour_per_level, m.cross_charge_per_level
        ));
        lines.push("Characteristics (27229859): Agility +1.5 % critical damage, Stamina +5 max health, Wisdom +1 % boss damage per point".into());
    }
    lines
}
