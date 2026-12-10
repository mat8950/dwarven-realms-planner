//! Runeforge Move candidates of an oath-generation save: the Unique / Flawless armour and jewellery of the bag and
//! stashes, the lines each can give (runeforge.rs), the gain of each line on the build, and the worn legendaries
//! that can take it with their rune cost:
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --release --example v2_moves -- <save.sav>`.

use dr_core::v2::planner::{BuildInput2, Probe2};
use dr_core::v2::runeforge;
use dr_core::v2::{GameData2, Planner2};

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).ok_or_else(|| anyhow::anyhow!("set DR_PLANNER_ROOT"))?;
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_moves <save.sav>"))?;
    let gd = GameData2::load(&root, "en")?;
    let mut p = Planner2::new(&gd);
    let view = p.open(save.as_ref())?;
    println!("lines a move can carry: {}", runeforge::movable_tags(&gd).iter().map(|t| t.rsplit('.').next().unwrap_or(t)).collect::<Vec<_>>().join(", "));
    println!("worn: {}", view.items.iter().map(|i| format!("{}:{}", i.slot.unwrap_or(99), i.rarity)).collect::<Vec<_>>().join(" "));
    println!("worn legendaries (targets):");
    for it in view.items.iter().filter(|i| i.rarity == runeforge::LEGENDARY) {
        let slots = it.slot.into_iter().collect::<Vec<_>>();
        if runeforge::can_receive(it.rarity, false, &slots) {
            println!("  slot {:>2} {:<30} moves {} -> next costs {} Ancestral", it.slot.unwrap_or(0), it.name, it.line_moves, runeforge::move_cost(it.line_moves));
        }
    }
    let build = BuildInput2::default();
    let base = p.compute(&build)?;
    println!("donors:");
    for c in p.inventory(save.as_ref())? {
        for it in c.items.iter().filter(|i| i.donor) {
            if it.movable.is_empty() {
                println!("  {} #{:<3} {:<34} no line can move", c.id, it.index, it.item.name);
                continue;
            }
            let probes: Vec<Probe2> = it.movable.iter().map(|a| Probe2::Plain(a.tag.clone(), a.value)).collect();
            let gains = p.analyze(&build, &probes)?;
            let roll = |tag: &str| gd.affixes.iter().filter(|r| r.tag == tag).map(|r| r.value + r.per_level * it.item.tier as f64).fold(f64::MIN, f64::max);
            let lines: Vec<String> = it.movable.iter().zip(&gains).map(|(a, g)| format!("{} {:.0} x{:.2}{} (dps {:+.2} %, hp {:+.2} %)", a.tag.rsplit('.').next().unwrap_or(&a.tag), a.value, a.value / roll(&a.tag), if it.item.lucky.contains(&a.tag) { " lucky" } else { "" }, g.dps * 100.0, g.max_health * 100.0)).collect();
            println!("  {} #{:<3} t{:<3} r{} {:<26} {}", c.id, it.index, it.item.tier, it.item.rarity, it.item.name, lines.join(" | "));
        }
    }
    println!("(build dps {:.0}, max health {:.0})", base.dps.total, base.derived.max_health);
    Ok(())
}
