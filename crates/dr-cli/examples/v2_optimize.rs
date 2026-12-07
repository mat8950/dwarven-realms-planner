//! Best builds for damage with the v2 engine:
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --example v2_optimize -- <save.sav> [dps|dps_boss] [lang]`.

use dr_core::v2::optimize::{Objective2, OptimizeOpts};
use dr_core::v2::{GameData2, Planner2};

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_optimize <save.sav> [dps|dps_boss] [lang]"))?;
    let objective = if std::env::args().nth(2).as_deref() == Some("dps_boss") { Objective2::DpsBoss } else { Objective2::Dps };
    let lang = std::env::args().nth(3).unwrap_or_else(|| "en".into());
    anyhow::ensure!(dr_core::v2::is_v2(&root), "{} is not a FORMAT 4 data root", root.display());
    let gd = GameData2::load(&root, &lang)?;
    let mut p = Planner2::new(&gd);
    p.open(save.as_ref())?;
    // OATH_BUDGET=<n>: oath points the search may place (default: the points spent in the save).
    let oath_budget = std::env::var("OATH_BUDGET").ok().and_then(|v| v.parse().ok());
    let o = p.optimize(&Default::default(), &OptimizeOpts { objective, oath_budget, ..Default::default() })?;
    println!("{:?}: current {:.0}; {} evaluations{} in {:.0} ms", o.objective, o.baseline_value, o.evaluated, if o.truncated { " (capped)" } else { "" }, o.elapsed_ms);
    for (i, r) in o.results.iter().enumerate() {
        println!("\n{}. {} [{} / {} / {}] {:.0} ({:+.1} %)", i + 1, r.label, r.stance_name, r.weapon, r.oath_name, r.value, r.delta_pct);
        for c in &r.changes {
            println!("   change: {c}");
        }
        for w in &r.why {
            println!("   why: {w}");
        }
        let rot: Vec<String> = r.rotation.iter().filter(|l| l.time_share_pct > 0.5).map(|l| format!("{} {:.0} % ({:.2}/s)", l.attack, l.time_share_pct, l.casts_per_sec)).collect();
        println!("   rotation: {}", rot.join(", "));
        for n in &r.notes {
            println!("   note: {n}");
        }
    }
    println!("\nnext stats to chase:");
    for s in o.stat_priorities.iter().take(8) {
        println!("  {:<40} +{:.4} -> {:+.2} %", s.name, s.delta, s.gain_pct);
    }
    Ok(())
}
