//! Native v2 engine for the "oath" generation of the game (build 27085696, UE 5.8, data FORMAT 4).
//!
//! The stat code of that build is C++ (no blueprint bytecode to run), so this engine re-implements the
//! pipeline reversed in `research/patch-27085696/FORMULES.md` on top of the extracted tables. What the
//! game data does not give is kept in `assumptions.rs` and reported with every computation.

pub mod assumptions;
pub mod catalog;
pub mod combat;
pub mod data;
pub mod dps;
pub mod optimize;
pub mod planner;
pub mod rupture;
pub mod runeforge;
pub mod runes;
pub mod save;
pub mod stats;

use std::path::Path;

pub use catalog::Catalog2;
pub use data::GameData2;
pub use planner::Planner2;

/// Data FORMAT of the extracted root (`data/extracted/FORMAT`), 0 when missing.
pub fn data_format(root: &Path) -> u32 {
    std::fs::read_to_string(root.join("data/extracted/FORMAT")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Whether the extracted data at `root` is of the oath generation (FORMAT 4 and later).
pub fn is_v2(root: &Path) -> bool {
    data_format(root) >= 4
}
