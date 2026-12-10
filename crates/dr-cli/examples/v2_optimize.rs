//! Best builds for damage with the v2 engine:
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --example v2_optimize -- <save.sav> [dps|dps_boss|max_health|effective_health|max_rupture] [lang]`.

use dr_core::v2::optimize::{Objective2, OptimizeOpts};
use dr_core::v2::{GameData2, Planner2};

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_optimize <save.sav> [dps|dps_boss|max_health|effective_health|max_rupture] [lang]"))?;
    let objective = match std::env::args().nth(2).as_deref() {
        Some("dps_boss") => Objective2::DpsBoss,
        Some("max_health") => Objective2::MaxHealth,
        Some("effective_health") => Objective2::EffectiveHealth,
        Some("max_rupture") => Objective2::MaxRupture,
        _ => Objective2::Dps,
    };
    let lang = std::env::args().nth(3).unwrap_or_else(|| "en".into());
    anyhow::ensure!(dr_core::v2::is_v2(&root), "{} is not a FORMAT 4 data root", root.display());
    let gd = GameData2::load(&root, &lang)?;
    let mut p = Planner2::new(&gd);
    p.open(save.as_ref())?;
    // OATH_BUDGET=<n>: oath points the search may place (default: the points spent in the save).
    let oath_budget = std::env::var("OATH_BUDGET").ok().and_then(|v| v.parse().ok());
    // OUTER_POINTS=<n>: outer tree points to place again (default: the save's outer nodes stay).
    let outer_points = std::env::var("OUTER_POINTS").ok().and_then(|v| v.parse().ok());
    // HIT_MULT, HITS, KILL_SECONDS, DEEPENED=1, STONEWARD=1: what the rupture limits assume about the enemies.
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    let mut rupture = dr_core::v2::rupture::RuptureOpts::default();
    rupture.hit_mult = env("HIT_MULT").unwrap_or(rupture.hit_mult);
    rupture.hits = env("HITS").unwrap_or(rupture.hits);
    rupture.kill_seconds = env("KILL_SECONDS");
    rupture.deepened = env("DEEPENED").is_some_and(|v| v > 0.0);
    rupture.stoneward = env("STONEWARD").is_some_and(|v| v > 0.0);
    // VIGOR, STEADFAST: Fellowship ranks (not in the save).
    let mut build = dr_core::v2::planner::BuildInput2::default();
    build.situation.fellowship_vigor = env("VIGOR").unwrap_or(0.0) as i64;
    build.situation.fellowship_steadfast = env("STEADFAST").unwrap_or(0.0) as i64;
    let o = p.optimize(&build, &OptimizeOpts { objective, oath_budget, outer_points, rupture, ..Default::default() })?;
    println!("{:?}: current {:.0}; {} evaluations{} in {:.0} ms", o.objective, o.baseline_value, o.evaluated, if o.truncated { " (capped)" } else { "" }, o.elapsed_ms);
    for (i, r) in o.results.iter().enumerate() {
        println!("\n{}. {} [{} / {} / {}] {:.1} ({:+.1} %)", i + 1, r.label, r.stance_name, r.weapon, r.oath_name, r.value, r.delta_pct);
        println!("   rupture: survive {:.1}, clear {:.1}, max {:.1}; dps {:.0}, max health {:.0}", r.rupture.survive, r.rupture.kill, r.rupture.max, r.dps, r.max_health);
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
    let h = &o.health;
    let c = &h.chain;
    println!(
        "\nmax health {:.0} = flat {:.0} x {:.3} (%) x {:.3} (vigor) x {:.3} (bulwark {}) x {:.3} (endless) x {:.3} (forged); effective {:.0}",
        h.max_health, c.flat, c.pct, c.vigor, c.bulwark, c.bulwark_copies, c.endless, c.forged, h.effective_health
    );
    for l in &h.levers {
        println!("  {:<16} +{:<8} -> max health {:+.2} %, effective {:+.2} %, dps {:+.2} %, survive {:+.2} ruptures", l.key, l.delta, l.max_health_pct, l.effective_health_pct, l.dps_pct, l.survive_levels);
    }
    let r = &o.rupture;
    println!(
        "\nrupture (best completed {}, {:.2} s an enemy{}): survive {:.1}, clear {:.1}, max {:.1}, map danger from {}; max health {:.0}, armor {:.0}, damage reduction {:.1} %, dps {:.0}",
        r.best, r.opts.seconds(), if r.calibrated { " calibrated" } else { "" }, r.limit.survive, r.limit.kill, r.limit.max, r.limit.danger, r.max_health, r.armor, r.damage_reduction * 100.0, r.dps
    );
    for row in &r.rows {
        println!("  R{:<5} hit {:>12.0} ({:>7.1} % hp)  armor {:>5.1} %  enemy hp {:>14.0}  kill {:>10.2} s", row.rupture, row.hit, row.hit_pct, row.armor_reduction * 100.0, row.enemy_health, row.kill_seconds);
    }
    Ok(())
}
