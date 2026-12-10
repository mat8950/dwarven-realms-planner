//! Rune words of socketed items (build 27252897, reversed from the exe; research/patch-27085696/RUNES-27252897.md).
//!
//! Only weapons, chests and gloves take runes. Two adjacent runes spell a word, and the word adds lines of
//! one stat to its item:
//! - The pair table (0x8a51460, 10 entries `{runeA, runeB, weapon stat, chest stat, gloves stat}`, either
//!   order) is read by 0x506ec40.
//! - The word builder is 0x5064c60, called by 0x5087481. The value of a word is set by 0x508da30.
//!
//! Rules (CONFIRMED in the code unless marked):
//! - Rune kinds (0x5080460):
//!   - Common Iron 1, Edge 2, Root 3, Ash 4;
//!   - Element 5, Deep 6;
//!   - Ancestral and Forgefather 7.
//! - An Ancestral or Forgefather rune spells as the nearest Common rune of its item. The search goes left
//!   first, then right. With no Common rune it spells nothing.
//! - Two or more runes: one word per adjacent pair. A lone rune spells the word of itself twice, with fewer
//!   lines.
//! - Lines per word:
//!   - damage words (Base Damage, Damage Bonus %, stance Damage Bonus, Critical Damage, stance Critical
//!     Damage, Critical Chance): 2, and 1 for a lone rune;
//!   - other words: 5, and 2 for a lone rune;
//!   - plus the item's extra lines: +1 for each Ancestral rune, +2 for each Forgefather rune (0x50875b6).
//! - Value of a word: lines × the value of one line of its tag at the item's level (0x507b080). L is the item
//!   tier (INFERRED: the caller reads +0x4c of the item):
//!   - Damage %: 0.02 + 0.01 L. Armor %: 0.02 + 0.005 L.
//!   - Critical chance (base or stance): 0.0085 ln L + 0.015 (Legendary 0.009775 ln L + 0.01725).
//!   - Armor: the armor line of DRBalanceArmor (Legendary: × LegendaryPerBase × base × 1.15).
//!   - Other tags: the `DT_Base_Item_Attributes` row of the tag, Value + L × AddedValuePerLevel
//!     (Legendary: L × Value × 0.575).
//! - Damage Reduction words give 0.04 each (0.02 with a flag of the word, not traced), 0.08 at most in all.
//! - Element and Deep runes, and the words they spell (sigil damage, overcharge, fusions…), are not counted.

use super::data::GameData2;
use super::save::SaveItem;
use super::stats::stance_tags;

/// Socket slot of an item: weapon, chest or gloves (the pair table's columns).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuneSlot {
    Weapon = 1,
    Chest = 2,
    Gloves = 3,
}

const LEGENDARY: u8 = 3;

/// 0x8a51460: (rune A, rune B, stat in a weapon, in a chest, in gloves).
const PAIRS: [(u8, u8, u8, u8, u8); 10] = [
    (1, 1, 1, 2, 3),
    (1, 4, 3, 4, 5),
    (1, 2, 6, 6, 6),
    (1, 3, 13, 13, 13),
    (2, 2, 7, 7, 7),
    (2, 4, 8, 8, 8),
    (2, 3, 9, 9, 9),
    (3, 3, 10, 10, 10),
    (3, 4, 11, 11, 11),
    (4, 4, 12, 12, 12),
];

/// Word stats (0x505aa60 names, 0x508e860 tags).
const BASE_DAMAGE: u8 = 1;
const ARMOR: u8 = 2;
const DAMAGE_BONUS: u8 = 3;
const ARMOR_BONUS: u8 = 4;
const STANCE_DAMAGE: u8 = 5;
const CRIT_DAMAGE: u8 = 6;
const STANCE_CRIT_DAMAGE: u8 = 7;
const CRIT_CHANCE: u8 = 8;
const LIFE_ON_HIT: u8 = 9;
const BASE_HEALTH: u8 = 10;
const LIFE_STEAL_CHANCE: u8 = 11;
const DAMAGE_REDUCTION: u8 = 12;
const HEALTH_REGEN: u8 = 13;

/// Damage words: the mask 0x1ea of 0x5064c60.
fn is_damage_word(stat: u8) -> bool {
    matches!(stat, BASE_DAMAGE | DAMAGE_BONUS | STANCE_DAMAGE | CRIT_DAMAGE | STANCE_CRIT_DAMAGE | CRIT_CHANCE)
}

pub fn stat_name(stat: u8) -> &'static str {
    match stat {
        BASE_DAMAGE => "Base Damage",
        ARMOR => "Armor",
        DAMAGE_BONUS => "Damage Bonus %",
        ARMOR_BONUS => "Armor Bonus %",
        STANCE_DAMAGE => "stance Damage Bonus",
        CRIT_DAMAGE => "Critical Damage",
        STANCE_CRIT_DAMAGE => "stance Critical Damage",
        CRIT_CHANCE => "Critical Chance",
        LIFE_ON_HIT => "Life Steal Amount",
        BASE_HEALTH => "Base Health",
        LIFE_STEAL_CHANCE => "Life Steal Chance",
        DAMAGE_REDUCTION => "Damage Reduction",
        HEALTH_REGEN => "Health Regeneration",
        _ => "?",
    }
}

const A: &str = "EasyRPG.Attributes.";

/// Tags a word stat adds to (0x508e860). The stance stats go to the current stance's tag, the one that counts.
fn stat_tags(stat: u8, stance: u8) -> Vec<String> {
    let dmg = |s: &str| format!("{A}DamageSystem.Damage.{s}");
    let st = stance_tags(stance);
    match stat {
        BASE_DAMAGE => vec![format!("{A}Base.Damage")],
        ARMOR => vec![format!("{A}Base.Armor")],
        DAMAGE_BONUS => vec![format!("{A}Base.Damage%")],
        ARMOR_BONUS => vec![format!("{A}Base.Armor%")],
        STANCE_DAMAGE => st.map(|s| dmg(s.damage)).into_iter().collect(),
        CRIT_DAMAGE => vec![format!("{A}Base.CriticalDamage")],
        STANCE_CRIT_DAMAGE => st.map(|s| dmg(s.crit_damage)).into_iter().collect(),
        CRIT_CHANCE => vec![format!("{A}Base.CriticalChance")],
        LIFE_ON_HIT => vec![dmg("LifeSteal")],
        BASE_HEALTH => vec![format!("{A}Base.MaxHealth")],
        LIFE_STEAL_CHANCE => vec![dmg("LifeStealChance%")],
        DAMAGE_REDUCTION => vec![format!("{A}Base.DamageReduction%")],
        HEALTH_REGEN => vec![format!("{A}Base.HealthRegeneration")],
        _ => Vec::new(),
    }
}

/// Value of one line of `tag` at item level `level` (0x507b080).
pub fn line_value(gd: &GameData2, tag: &str, level: i64, rarity: u8) -> Option<f64> {
    let l = level.max(0) as f64;
    let legendary = rarity == LEGENDARY;
    let (base, per) = match tag.strip_prefix(A) {
        Some("SigilDamage%" | "Abilities.PrimarySigil.DamageMultiplier" | "Abilities.SecondarySigil.DamageMultiplier") => (0.03, 0.005),
        Some("Base.Damage%") => (0.02, 0.01),
        Some("Base.Armor%") => (0.02, 0.005),
        _ => {
            let row = gd.affixes.iter().find(|a| a.tag == tag)?;
            (row.value, row.per_level)
        }
    };
    let crit_chance = tag == format!("{A}Base.CriticalChance") || super::stats::STANCE_TAGS.iter().any(|s| tag == format!("{A}DamageSystem.Damage.{}", s.crit_chance));
    if crit_chance {
        let ln = (level.max(1) as f64).ln();
        return Some(if legendary { 0.009775 * ln + 0.01725 } else { 0.0085 * ln + 0.015 });
    }
    if tag == format!("{A}Base.Armor") {
        let c = |k: &str, d: f64| gd.config_f64("DRBalanceArmor", k).unwrap_or(d);
        let knee = c("LineKneeLevel", 2.0).max(0.0);
        let line = c("LineBase", 3.0) + l.min(knee) * c("LineEarlyPerLevel", 1.0) + (l - knee).max(0.0) * c("LinePerLevel", 5.0);
        return Some(if legendary { line * c("LegendaryPerBase", 0.35) * base * 1.15 } else { line });
    }
    Some(if legendary { l * base * 0.575 } else { base + l * per })
}

/// Rune kind (0x5080460): Common 1-4 by name, Element 5, Deep 6, Ancestral/Forgefather 7; 0 unknown.
fn kind(gd: &GameData2, rune: &str) -> u8 {
    match rune {
        "Rune_Iron" => return 1,
        "Rune_Edge" => return 2,
        "Rune_Root" => return 3,
        "Rune_Ash" => return 4,
        _ => {}
    }
    match gd.runes.iter().find(|r| r.row == rune).map(|r| r.band.as_str()) {
        Some("Element") => 5,
        Some("Deep") => 6,
        Some("Ancestral" | "Forgefather") => 7,
        _ => 0,
    }
}

/// One word of an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub stat: u8,
    pub lines: i64,
    /// (tag, value) the word adds.
    pub tags: Vec<(String, f64)>,
}

/// Words of an item's sockets and what they add. Empty sockets are skipped (INFERRED: the game keeps the
/// filled ones in order). `notes` gets what is not counted.
pub fn words(gd: &GameData2, item: &SaveItem, sockets: &[Option<String>], slot: RuneSlot, stance: u8, notes: &mut Vec<String>) -> Vec<Word> {
    let runes: Vec<&str> = sockets.iter().flatten().map(String::as_str).collect();
    if runes.is_empty() {
        return Vec::new();
    }
    let kinds: Vec<u8> = runes.iter().map(|r| kind(gd, r)).collect();
    // Extra lines on every word: +1 an Ancestral rune, +2 a Forgefather rune (0x50875b6).
    let extra: i64 = runes
        .iter()
        .map(|r| match gd.runes.iter().find(|x| x.row == *r).map(|x| x.band.as_str()) {
            Some("Ancestral") => 1,
            Some("Forgefather") => 2,
            _ => 0,
        })
        .sum();
    // Ancestral and Forgefather runes spell as the nearest Common rune, searching left first.
    let spelled: Vec<u8> = (0..kinds.len())
        .map(|i| {
            if kinds[i] != 7 {
                return kinds[i];
            }
            (0..i).rev().chain(i + 1..kinds.len()).map(|j| kinds[j]).find(|k| (1..=4).contains(k)).unwrap_or(7)
        })
        .collect();
    let mut pairs: Vec<(u8, u8, bool)> = spelled.windows(2).map(|w| (w[0], w[1], false)).collect();
    if spelled.len() == 1 {
        pairs.push((spelled[0], spelled[0], true));
    }
    let mut out = Vec::new();
    let mut dr_left = 0.08;
    for (a, b, lone) in pairs {
        if a == 5 || b == 5 || a == 6 || b == 6 {
            notes.push(format!("Rune word with an Element or Deep rune ({slot:?}): not counted"));
            continue;
        }
        let Some(p) = PAIRS.iter().find(|p| (p.0 == a && p.1 == b) || (p.0 == b && p.1 == a)) else {
            continue;
        };
        let stat = match slot {
            RuneSlot::Weapon => p.2,
            RuneSlot::Chest => p.3,
            RuneSlot::Gloves => p.4,
        };
        let lines = match (is_damage_word(stat), lone) {
            (true, false) => 2,
            (true, true) => 1,
            (false, false) => 5,
            (false, true) => 2,
        } + extra;
        let tags: Vec<(String, f64)> = if stat == DAMAGE_REDUCTION {
            let v = 0.04_f64.min(dr_left).max(0.0);
            dr_left -= v;
            stat_tags(stat, stance).into_iter().map(|t| (t, v)).collect()
        } else {
            stat_tags(stat, stance).into_iter().filter_map(|t| line_value(gd, &t, item.tier, item.rarity).map(|v| (t, v * lines as f64))).collect()
        };
        out.push(Word { stat, lines, tags });
    }
    if kinds.contains(&6) {
        notes.push(format!("Deep runes ({slot:?}): their +1 to a sigil upgrade is not counted"));
    }
    out
}

/// Oathwords an item's sockets spell (DT_Oathwords): the row's runes, in order, in adjacent sockets of an item
/// of its slot ("The right runes in the right order wake an oathword"; contiguous inside more sockets inferred).
/// Rows without runes (Ember Grip, Thane's Verdict in 27252897) are never woken.
pub fn oathwords<'a>(gd: &'a GameData2, sockets: &[Option<String>], slot: RuneSlot) -> Vec<&'a super::data::OathwordRow> {
    let name = match slot {
        RuneSlot::Weapon => "Weapon",
        RuneSlot::Chest => "Chest",
        RuneSlot::Gloves => "Gloves",
    };
    let have: Vec<&str> = sockets.iter().map(|s| s.as_deref().unwrap_or("")).collect();
    gd.oathwords
        .iter()
        .filter(|o| o.slot == name && !o.runes.is_empty() && o.runes.len() <= have.len())
        .filter(|o| have.windows(o.runes.len()).any(|w| w.iter().zip(&o.runes).all(|(a, b)| *a == b.as_str())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_table_is_symmetric_lookup() {
        // Iron + Ash in gloves gives the stance's Damage Bonus, whatever the order.
        let find = |a: u8, b: u8| PAIRS.iter().find(|p| (p.0 == a && p.1 == b) || (p.0 == b && p.1 == a)).map(|p| p.4);
        assert_eq!(find(1, 4), Some(STANCE_DAMAGE));
        assert_eq!(find(4, 1), Some(STANCE_DAMAGE));
        assert_eq!(find(3, 3), Some(BASE_HEALTH));
        assert!(is_damage_word(BASE_DAMAGE) && !is_damage_word(BASE_HEALTH));
    }
}
