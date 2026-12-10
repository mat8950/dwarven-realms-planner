//! Source lines of an oath-generation save whose label contains a filter (default "rune word"):
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --release --example v2_sources -- <save.sav> [filter]`.

use dr_core::v2::{GameData2, Planner2};

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).ok_or_else(|| anyhow::anyhow!("set DR_PLANNER_ROOT"))?;
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_sources <save.sav> [filter]"))?;
    let filter = std::env::args().nth(2).unwrap_or_else(|| "rune word".into());
    let gd = GameData2::load(&root, "en")?;
    let mut p = Planner2::new(&gd);
    p.open(save.as_ref())?;
    let v = p.compute(&Default::default())?;
    for s in v.sources.iter().filter(|s| s.source.contains(&filter)) {
        println!("{:<40} {:<60} {:.4}", s.source, s.tag, s.value);
    }
    Ok(())
}
