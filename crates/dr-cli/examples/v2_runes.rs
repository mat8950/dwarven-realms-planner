//! Best rune arrangement for the weapon, chest and gloves of an oath-generation save, by DPS:
//! `DR_PLANNER_ROOT=<FORMAT 4 root> cargo run --release --example v2_runes -- <save.sav> [dps|boss|health|rupture]`.
//!
//! Each item keeps its socket count. Sockets take any rune of `STOCK` (`Rune_X=n,...`; default: the Atlantia
//! screenshot of 10 Dec 2026), at most n of each in all, the runes socketed now counted in. Deep and Element
//! runes only count through the oathwords they spell. The search is coordinate descent: each item
//! exhaustively, the others fixed, until nothing improves.

use dr_core::v2::optimize::OptimizeOpts;
use dr_core::v2::planner::{BuildInput2, ItemEdit, ItemView2};
use dr_core::v2::rupture::{self, Defense};
use dr_core::v2::{GameData2, Planner2};

const STOCK: &str = "Rune_Iron=27,Rune_Edge=90,Rune_Root=100,Rune_Ash=110,Rune_Ember=38,Rune_Storm=65,Rune_Bone=49,Rune_Vein=3,Rune_Delve=55,Rune_Anvil=46,Rune_Hearth=32,Rune_Thane=4";

fn main() -> anyhow::Result<()> {
    let root = std::env::var_os("DR_PLANNER_ROOT").map(std::path::PathBuf::from).ok_or_else(|| anyhow::anyhow!("set DR_PLANNER_ROOT"))?;
    let save = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_runes <save.sav> [dps|boss|health|rupture]"))?;
    let objective = std::env::args().nth(2).unwrap_or_else(|| "dps".into());
    let gd = GameData2::load(&root, "en")?;
    let mut p = Planner2::new(&gd);
    let view = p.open(save.as_ref())?;
    // (label, equipment slot or None for the weapon, the item).
    let mut items: Vec<(&str, Option<u8>, ItemView2)> = Vec::new();
    if let Some(w) = view.weapon.clone() {
        items.push(("weapon", None, w));
    }
    for (label, slot) in [("chest", 1u8), ("gloves", 3u8)] {
        if let Some(it) = view.items.iter().find(|i| i.slot == Some(slot)) {
            items.push((label, Some(slot), it.clone()));
        }
    }
    items.retain(|(_, _, it)| !it.sockets.is_empty());
    // Runes available: the stock plus what the items hold now.
    let mut avail: std::collections::BTreeMap<String, usize> = std::env::var("STOCK")
        .unwrap_or_else(|_| STOCK.into())
        .split(',')
        .filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().parse().unwrap_or(0))))
        .collect();
    for r in items.iter().flat_map(|(_, _, it)| it.sockets.iter().flatten()) {
        *avail.entry(r.clone()).or_insert(0) += 1;
    }
    let mut sockets: Vec<Vec<Option<String>>> = items.iter().map(|(_, _, it)| it.sockets.clone()).collect();

    let build = |sockets: &[Vec<Option<String>>]| {
        let mut b = BuildInput2::default();
        b.situation.fellowship_vigor = std::env::var("VIGOR").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        b.situation.fellowship_steadfast = std::env::var("STEADFAST").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        for ((_, slot, it), s) in items.iter().zip(sockets) {
            let edit = ItemEdit { attributes: it.attributes.clone(), sockets: Some(s.clone()), monogram: Some(it.monogram.clone()) };
            match slot {
                None => b.weapon = Some(edit),
                Some(k) => {
                    b.items.insert(*k, edit);
                }
            }
        }
        b
    };
    // Rupture options calibrated as the optimizer does: the current build clears the save's best rupture.
    let mut oo = OptimizeOpts::default();
    oo.rupture.stoneward = std::env::var("STONEWARD").is_ok_and(|v| v == "1");
    let ro = p.optimize(&build(&sockets), &oo)?.rupture.opts;
    let limit = |v: &dr_core::v2::planner::StatsView2| {
        let d = Defense { max_health: v.derived.max_health, armor: v.derived.armor, damage_reduction: v.derived.damage_reduction, dps: v.dps.total };
        rupture::limits(&gd, &d, &ro)
    };
    // (objective value, dps, max health, survive, clear).
    let score = |p: &mut Planner2, sockets: &[Vec<Option<String>>]| -> anyhow::Result<(f64, f64, f64, f64, f64)> {
        let v = p.compute(&build(sockets))?;
        let l = limit(&v);
        let key = match objective.as_str() {
            "boss" => v.dps.total_boss,
            "health" => v.derived.max_health,
            "rupture" => l.max,
            _ => v.dps.total,
        };
        Ok((key, v.dps.total, v.derived.max_health, l.survive, l.kill))
    };
    let start = score(&mut p, &sockets)?;
    println!("now: dps {:.0}, max health {:.0}, survive R{:.1}, clear R{:.1}", start.1, start.2, start.3, start.4);
    for ((label, _, _), s) in items.iter().zip(&sockets) {
        println!("  {label:<7} {}", names(s));
    }

    let alphabet: Vec<String> = avail.keys().cloned().collect();
    let fits = |all: &[Vec<Option<String>>]| {
        let mut used: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for r in all.iter().flatten().flatten() {
            *used.entry(r.as_str()).or_insert(0) += 1;
        }
        used.iter().all(|(r, n)| avail.get(*r).is_some_and(|a| n <= a))
    };
    let mut best = start;
    loop {
        let mut improved = false;
        for i in 0..items.len() {
            let n = sockets[i].len();
            let mut idx = vec![0usize; n];
            loop {
                let cand: Vec<Option<String>> = idx.iter().map(|k| Some(alphabet[*k].clone())).collect();
                let mut trial = sockets.clone();
                trial[i] = cand;
                if fits(&trial) {
                    let s = score(&mut p, &trial)?;
                    if s.0 > best.0 * (1.0 + 1e-9) {
                        best = s;
                        sockets = trial;
                        improved = true;
                    }
                }
                // Next combination.
                let mut k = 0;
                while k < n {
                    idx[k] += 1;
                    if idx[k] < alphabet.len() {
                        break;
                    }
                    idx[k] = 0;
                    k += 1;
                }
                if k == n {
                    break;
                }
            }
        }
        if !improved {
            break;
        }
    }
    println!(
        "best ({objective}, runes of the stock): dps {:.0} ({:+.1} %), max health {:.0} ({:+.1} %), survive R{:.1}, clear R{:.1}",
        best.1,
        100.0 * (best.1 / start.1 - 1.0),
        best.2,
        100.0 * (best.2 / start.2 - 1.0),
        best.3,
        best.4
    );
    for ((label, _, _), s) in items.iter().zip(&sockets) {
        println!("  {label:<7} {}", names(s));
    }
    Ok(())
}

fn names(s: &[Option<String>]) -> String {
    s.iter().map(|r| r.as_deref().unwrap_or("-").trim_start_matches("Rune_").to_string()).collect::<Vec<_>>().join(" - ")
}
