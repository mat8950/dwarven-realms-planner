//! The Runeforge's Move (build 27252897): a flat line of a Unique or Flawless armour or jewellery piece moves onto a
//! legendary one, and the donor is destroyed. The game lights up the items that fit, but it does not say which
//! lines can move. This module applies its rules, read in the exe (RVAs of `ProjectAlpha-Win64-Shipping.exe`):
//!
//! - 0x4f74c00 checks a move:
//!   - the donor's rarity must be Unique or Flawless ("TopRarity");
//!   - the target must be Legendary ("RightRarity");
//!   - both must be armour or jewellery (0x4f73480: not a weapon, not the Heart or Pet slot, "OnlyArmour").
//! - 0x4f74aa0 lists the lines that can move: the donor's lines whose tag is in `FDRRuneforge::RollableLines`
//!   (0x4f77ff0: DT_Base_Item_Attributes rows with `CanBeRolledOnItem`) and that pass 0x4f734e0.
//! - 0x4f734e0 accepts a tag when:
//!   - it is not a fixed affix (0x5039fc0 `IsFixedAffixTag`: the row's `AddedValuePerLevel` is 0);
//!   - its name has none of `%`, `Chance`, `Critical`, `Multiplier`;
//!   - it does not start with `EasyRPG.Attributes.Abilities.` ("Percentages and chances can't move").
//! - 0x4f75500 gives the cost: `LineMoves` of the target (+0xa8) + 1 Ancestral runes, before the forge's discount
//!   ("Each move onto the same legendary costs one more Ancestral rune").

use super::data::GameData2;

pub const UNIQUE: u8 = 2;
pub const LEGENDARY: u8 = 3;
pub const FLAWLESS: u8 = 4;
/// Equipment slots 0x4f73480 refuses (`SLOT_TAGS`: Heart, Pet).
const NOT_ARMOUR: [u8; 2] = [10, 14];

/// Whether a line of this tag can move (0x4f734e0 and `RollableLines`).
pub fn movable(gd: &GameData2, tag: &str) -> bool {
    let named_ok = !["%", "Chance", "Critical", "Multiplier"].iter().any(|s| tag.contains(s)) && !tag.starts_with("EasyRPG.Attributes.Abilities.");
    let rows: Vec<_> = gd.affixes.iter().filter(|a| a.tag == tag).collect();
    named_ok && rows.iter().any(|a| a.rollable) && !rows.iter().any(|a| a.per_level == 0.0)
}

/// Every tag a move can carry, in the table's order.
pub fn movable_tags(gd: &GameData2) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in &gd.affixes {
        if !out.contains(&a.tag) && movable(gd, &a.tag) {
            out.push(a.tag.clone());
        }
    }
    out
}

/// Armour or jewellery (0x4f73480): an equipment item that is not a weapon and does not go in the Heart or Pet slot.
pub fn armour_or_jewellery(weapon: bool, slots: &[u8]) -> bool {
    !weapon && !slots.is_empty() && !slots.iter().any(|s| NOT_ARMOUR.contains(s))
}

pub fn can_donate(rarity: u8, weapon: bool, slots: &[u8]) -> bool {
    matches!(rarity, UNIQUE | FLAWLESS) && armour_or_jewellery(weapon, slots)
}

pub fn can_receive(rarity: u8, weapon: bool, slots: &[u8]) -> bool {
    rarity == LEGENDARY && armour_or_jewellery(weapon, slots)
}

/// Ancestral runes the next move onto a legendary costs before the forge's discount.
pub fn move_cost(line_moves: i64) -> i64 {
    line_moves.max(0) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_pet_and_weapons_take_no_move() {
        assert!(armour_or_jewellery(false, &[1]));
        assert!(armour_or_jewellery(false, &[6, 7]));
        assert!(!armour_or_jewellery(false, &[10]));
        assert!(!armour_or_jewellery(false, &[14]));
        assert!(!armour_or_jewellery(true, &[]));
        assert!(can_donate(UNIQUE, false, &[0]) && can_donate(FLAWLESS, false, &[0]) && !can_donate(LEGENDARY, false, &[0]));
        assert!(can_receive(LEGENDARY, false, &[0]) && !can_receive(UNIQUE, false, &[0]));
        assert_eq!(move_cost(0), 1);
        assert_eq!(move_cost(3), 4);
    }
}
