//! Stats and DPS of an oath-generation save with the native v2 engine:
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --example v2_stats -- <save.sav> [lang]`.

use dr_core::v2::{GameData2, Planner2};

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_stats <save.sav> [lang]"))?;
    let lang = std::env::args().nth(2).unwrap_or_else(|| "en".into());
    anyhow::ensure!(dr_core::v2::is_v2(&root), "{} is not a FORMAT 4 data root", root.display());
    let gd = GameData2::load(&root, &lang)?;
    if !gd.missing.is_empty() {
        println!("tables missing from this root: {}", gd.missing.join(", "));
    }
    let mut p = Planner2::new(&gd);
    let ch = p.open(save.as_ref())?;
    println!("{} level {} {} stance {} ({}), {} skill points unspent", ch.name, ch.level, ch.race, ch.stance, dr_core::v2::planner::stance_name(ch.stance), ch.skill_points);
    println!("characteristics {:?}", ch.characteristics.iter().map(|(k, v)| (k.rsplit('.').next().unwrap_or(k), v)).collect::<Vec<_>>());
    for (stance, o) in &ch.oaths {
        println!("oath {} ({}): ranks {:?} choices {:?}", o.subclass, dr_core::v2::planner::stance_name(*stance), o.ranks, o.choices);
    }
    println!("cards {:?}", ch.cards);
    println!("status effects {:?}", ch.status_effects);
    for it in ch.weapon.iter().chain(&ch.items) {
        let lines: Vec<String> = it.attributes.iter().map(|a| format!("{} {:.4}", a.tag.rsplit('.').next().unwrap_or(&a.tag), a.value)).collect();
        println!(
            "  [{:>2}] {:<28} r{} t{:<3} {}{}{}",
            it.slot.map(|s| s.to_string()).unwrap_or("W".into()),
            it.name,
            it.rarity,
            it.tier,
            lines.join(", "),
            it.monogram.as_deref().map(|m| format!(" | monogram {}", m.rsplit('.').next().unwrap_or(m))).unwrap_or_default(),
            if it.sockets.is_empty() { String::new() } else { format!(" | sockets {:?}", it.sockets) }
        );
    }
    let s = p.compute(&Default::default())?;
    let d = &s.derived;
    println!("\nmax health {:.1} (saved {:.1}), regen {:.2}/s, recovery limit {:.1}/s", d.max_health, ch.health, d.health_regen, d.recovery_limit);
    println!("armor {:.1} -> {:.1} % of hits, damage reduction {:.1} %, effective health {:.0}", d.armor, d.armor_reduction * 100.0, d.damage_reduction * 100.0, d.effective_health);
    println!("energy {:.1} (saved {:.1}), regen {:.2}/s", d.max_energy, ch.energy, d.energy_regen);
    println!(
        "damage {:.2} more x{:.3} choice +{:.1} % endless +{:.1} %, crit {:.1} % x{:.2}, attack speed +{:.1} %, boss x{:.3}",
        d.damage,
        d.more,
        d.choice * 100.0,
        d.endless * 100.0,
        d.crit_chance * 100.0,
        1.0 + d.crit_damage,
        d.attack_speed * 100.0,
        d.boss_mult
    );
    println!("sigils: crit {:.1} % x{:.2}, charge speed +{:.1} %, damage +{:.1} %", d.sigil_crit_chance * 100.0, d.sigil_crit_damage, d.sigil_charge_speed * 100.0, d.sigil_damage * 100.0);
    println!("cards: more x{:.3}, crits x{:.3}, elites/bosses x{:.3}", s.cards.more, s.cards.crit_more, s.cards.boss_more);
    let x = &s.dps;
    println!("\nplayer hit {:.0}; time in weapon attacks {:.0} %, in basic swings {:.0} %", x.player_hit, x.attack_time_share * 100.0, x.basic_share * 100.0);
    for a in x.attacks.iter().chain([&x.basic]) {
        println!(
            "  {:<9} {:<24} hit {:>10.0} +hooks {:>9.0}  t {:.3}s cost {:>4.1}  {:.3}/s  dps {:>10.0}  boss {:>10.0}",
            a.slot, a.name, a.hit, a.extra, a.cast_time, a.energy, a.casts_per_sec, a.dps, a.dps_boss
        );
    }
    for g in &x.sigils {
        println!(
            "  {:<9} {:<24} hit {:>8.0} (linked {:>8.0}) skill x{:.3} scale x{:.2} crit {:.0} % x{:.2}  needs {} | {:.2} charges/s {:.3} fires/s ({:.3} linked, {:.3} basic, {:.3} cross, ceiling {})  dps {:>10.0}  boss {:>10.0}",
            g.slot,
            g.name,
            g.hit,
            g.hit_linked,
            g.skill_mult,
            g.base_scale,
            g.crit_chance * 100.0,
            g.crit_mult,
            g.charges_needed,
            g.charges_per_sec,
            g.fires_per_sec,
            g.fires_linked_per_sec,
            g.fires_basic_per_sec,
            g.fires_cross_per_sec,
            g.ceiling_per_sec.map(|c| format!("{c}/s")).unwrap_or("none".into()),
            g.dps,
            g.dps_boss
        );
        println!("            hits a fire {:.2} (on the targets {:.2})", g.hits_per_fire, g.hits_on_targets);
    }
    for m in &x.minions {
        println!("  minion    {:<24} x{:<2} scale {:.2} {:.2} attacks/s hit {:>10.0}  dps {:>10.0}  boss {:>10.0}", m.row, m.count, m.damage_scale, m.attacks_per_sec, m.hit, m.dps, m.dps_boss);
    }
    println!("  total dps {:.0}, on elites/bosses {:.0}", x.total, x.total_boss);
    // `V2_TRACE=<tag part>`: the sources of the matching attributes.
    if let Ok(t) = std::env::var("V2_TRACE") {
        println!("\nsources of *{t}*:");
        for l in s.sources.iter().filter(|l| l.tag.contains(&t)) {
            println!("  {:<40} {:<60} {:.4}", l.source, l.tag, l.value);
        }
        for (k, v) in s.attributes.iter().filter(|(k, _)| k.contains(&t)) {
            println!("  = {k} {v:.4}");
        }
    }
    println!("\nassumptions:");
    for a in &s.assumptions {
        println!("  - {a}");
    }
    println!("({:.1} ms)", s.elapsed_ms);
    Ok(())
}
