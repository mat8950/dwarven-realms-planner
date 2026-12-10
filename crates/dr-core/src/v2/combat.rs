//! Combat shapes that no stat table holds, read from the game's own texts and tables:
//! - hits per sigil fire (DT_SigilTrees: the "What it is" / "What it does" defaults and the answers taken, with
//!   their ranks from the save's `Order`);
//! - the necromancer's army (DT_MinionGroups / DT_MinionInfo);
//! - monogram stacks (Bloodlust, Draw Life, Runelight).
//!
//! Every number here comes from a text, not from traced code: `research/patch-27085696/SOURCES-27252897.md`
//! lists each one with its source.

use std::collections::BTreeMap;

use serde::Serialize;

use super::data::{GameData2, SigilTreeRow};
use super::save::SigilTreeState;

/// How a sigil's hits meet a pack: `Area` hits every enemy in its reach with each hit, `Spread` shares its hits
/// among the enemies (a lone enemy takes them all).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Reach {
    Area,
    Spread,
}

/// The hits of one fire on one enemy, in units of one sigil hit (bonus hits at their share).
#[derive(Clone, Debug, Serialize)]
pub struct Volley {
    pub hits: f64,
    pub reach: Reach,
    /// Answers counted (with their factor) and answers not counted (conditional or not modelled).
    pub counted: Vec<String>,
    pub skipped: Vec<String>,
}

impl Volley {
    /// Damage of a fire on `targets` enemies standing in its reach, in sigil hits.
    pub fn on(&self, targets: f64) -> f64 {
        match self.reach {
            Reach::Area => self.hits * targets.max(1.0),
            Reach::Spread => self.hits,
        }
    }
}

/// Hits of a fire with no answer taken, from the defaults of DT_SigilTrees ("What it is" / "What it does").
pub fn base_hits(sigil: &str) -> Option<(f64, Reach)> {
    use Reach::*;
    Some(match sigil {
        "RainOfFlames" => (10.0, Area),     // "Its crater ... burns for 10 hits" (the meteor's own impact not counted)
        "CarnageOfFire" => (15.0, Area),    // "15 strikes, one every 0.3 s, each 2.4 m around"
        "DelusionOfZelkors" => (2.0, Area), // "2 mages. Each hurls one blast, 3.5 m around"
        "DragonFlame" => (6.0, Area),       // "hits 6 times in 2 s"
        "BurningShield" => (15.0, Area),    // "It burns 15 times in 4.5 s"
        "FireBeam" => (7.0, Area),          // "It burns for 1.8 s: 7 hits"
        "FireAtom" => (10.45, Area),        // "10 hits in 4.5 s, each 1% hotter than the last": 1.00 + ... + 1.09
        "FieryTotem" => (3.0, Area),        // "3 totems; each blasts everything within 5 m once"
        "ChainLightning" => (3.0, Spread),  // "3 leaps ... With only one enemy near, every leap strikes it again"
        "Spark" => (10.0, Area),            // "hits 5 times where it lands, then jumps once ... and hits 5 more times"
        "StaticCharge" => (5.0, Area),      // "5 shocks, 0.4 s apart"
        "LightningPlasma" => (8.0, Area),   // "It burns for 8 hits"
        "LightningTotem" => (8.0, Spread),  // "8 rounds ... Each bolt falls on a random enemy in reach"
        "Vortex" => (5.0, Area),            // "strikes 5 times"
        "EyeOfTheStorm" => (14.0, Area),    // "strikes 14 times"
        "FerocityOfWolves" => (12.0, Spread), // "3 wolves", "Each wolf leaps 4 times, from enemy to enemy"
        "StarBlades" => (8.0, Area),        // "strikes 8 times in a 4 m circle"
        "ElectricDragons" => (14.0, Area),  // "bites 14 times"
        "ArcaneOrb" => (4.0, Area),         // "4 orbs. They fly out and come home" (one hit an orb taken)
        "SpinnigBlade" => (11.0, Area),     // "11 hits, one every 0.3 s"
        "DeathBlades" => (5.0, Area),       // "5 hits, one every 0.5 s"
        "BloodDragons" => (24.0, Area),     // "6 dragons", "4 hits along a lane" each (random lanes: an upper bound)
        "ArcaneApocalypse" => (6.0, Spread), // "6 blasts ... under enemies all over the field"
        "Toxicity" => (10.0, Area),         // "hits everything inside 10 times"
        "ArcaneTotem" => (7.0, Area),       // "fire 7 rounds" (2 flames turning: one pass a round taken)
        "ArcaneSeed" => (10.0, Area),       // "lashes everything in reach 10 times"
        _ => return None,
    })
}

/// Answers taken in a sigil's tree with their points: question key (lower case) -> (answer id, points), and
/// the points of each question's leaf. A point is one entry of the save's `Order` ("Shape", "Life.leaf").
pub fn ranks(st: &SigilTreeState) -> (BTreeMap<String, (String, i64)>, BTreeMap<String, i64>) {
    let mut taken = BTreeMap::new();
    for a in &st.answers {
        let (k, v) = match (a["key"].as_str(), a["value"].as_str()) {
            (Some(k), Some(v)) => (k, v),
            _ => continue,
        };
        taken.insert(k.to_lowercase(), (v.to_string(), 0));
    }
    let mut leaves = BTreeMap::new();
    for o in st.order.iter().filter_map(|o| o.as_str()) {
        let o = o.to_lowercase();
        if let Some(q) = o.strip_suffix(".leaf") {
            *leaves.entry(q.to_string()).or_insert(0) += 1;
        } else if let Some(t) = taken.get_mut(&o) {
            t.1 += 1;
        }
    }
    for t in taken.values_mut() {
        t.1 = t.1.max(1);
    }
    (taken, leaves)
}

enum Fx {
    /// x on every hit of the fire.
    Mul(f64),
    /// Extra hits (at one sigil hit each).
    Add(f64),
    /// Extra hits on every third hit of the fire, at this share.
    PerThird(f64),
    /// The fire lands this many hits instead.
    Hits(f64),
    /// Not counted: why.
    Skip(&'static str),
    /// Changes nothing on the damage of a fire (aim, reach, charge, healing).
    None,
}

/// `r`: points in the answer (1 = taken). `a + b (r - 1)`.
fn lin(a: f64, b: f64, r: i64) -> f64 {
    a + b * (r - 1) as f64
}

/// The effect of an answer on a fire's hits. Specific answers first (their texts read one by one), then the
/// answers shared by many sigils, then a reading of "N% harder" texts without a condition.
fn effect(sigil: &str, q: &str, id: &str, r: i64, text: &str, more: &str) -> Fx {
    use Fx::*;
    match (sigil, id) {
        // Delusion of Zelkors.
        ("DelusionOfZelkors", "Conclave") => Mul(1.12 * 1.08f64.powi(r as i32 - 1)), // "The three together hit 12% harder than two did", "+1 mage ... together they hit 8% harder"
        ("DelusionOfZelkors", "ZelkorHimself") => Mul(1.10 * 1.08f64.powi(r as i32 - 1)), // "10% harder than all their blasts together"
        ("DelusionOfZelkors", "FireSpikes") => Mul(1.0 + lin(0.15, 0.08, r)), // "a fire spike ...: 15% of the blast", "+8% of the blast"
        ("DelusionOfZelkors", "HotterBlasts") => Mul(1.06),
        ("DelusionOfZelkors", "SecondVolley") => Mul(1.0 + lin(0.15, 0.08, r)), // "casts again 0.5 s later for 15% damage"
        ("DelusionOfZelkors", "PhantomMarch") => Mul(1.14 * 1.08f64.powi(r as i32 - 1)),
        ("DelusionOfZelkors", "ZelkorsShadow") => Mul(1.0 + lin(0.12, 0.08, r)),
        ("DelusionOfZelkors", "PartingFlame") => Mul(1.0 + lin(0.15, 0.08, r)), // "one more hit for 15% of all the blasts' damage together"
        ("DelusionOfZelkors", "FadingBurst") => Mul(1.0 + lin(0.15, 0.08, r)),  // "bursts ... for 15% of a blast"
        ("DelusionOfZelkors", "Encircle") => Mul(1.0 + 0.08 * (r - 1) as f64),  // "More: Blasts hit the encircled enemy 8% harder"
        // Burning Shield.
        ("BurningShield", "LongBurning") => Hits(if r >= 2 { 19.0 } else { 17.0 }), // "17 hits, 19 at two points"
        ("BurningShield", "FallingBlade") | ("BurningShield", "FireTide") => PerThird(lin(0.40, 0.15, r)), // "Every third hit ... for 40% damage", "+15%"
        ("BurningShield", "Bellows") => Skip("ramps while the ring stays still"),
        ("BurningShield", "WhiteHeart") => Mul(1.0 + lin(0.15, 0.08, r)), // "enemies within 1.5 m of its centre take 15% more", taken as the target
        ("BurningShield", "FireSwords") => Mul(1.06),
        ("BurningShield", "FireCross") => Skip("blades sweep what they pass"),
        ("BurningShield", "CorneredFire") => None,
        ("BurningShield", "BurningRemains") => Add(0.60 + lin(8.0, 3.0, r) * 0.12), // "an explosion for 60% damage, then 8 burns of 12%", "+3 burns"
        ("BurningShield", "FinalBlaze") => Add(lin(1.80, 0.60, r)),                 // "last hit ... hits 180% harder", "+60%"
        ("BurningShield", "PlantedRing") => Mul(1.0 + lin(0.10, 0.06, r)),
        ("BurningShield", "HeldOut") => Mul(1.0 + 0.08 * (r - 1) as f64),
        // Shared by many sigils.
        (_, "TwinFire") => Mul(1.0 + 0.08 * r as f64), // "An 8% chance to fire a second time", "+8% chance to fire twice"
        (_, "ThirdFire") => Mul(1.0 + lin(0.30, 0.15, r) / 3.0), // "Every third time it fires, it hits 30% harder", "+15%"
        (_, "StoredFire") | (_, "QuickFire") => None, // charge kits, counted with the charge
        (_, "DashFire") => Skip("fires on a dash"),
        (_, "HurtFire") | (_, "CalledByPain") => Skip("fires when a hit takes over 10% of your health"),
        (_, "KillEcho") | (_, "Haunting") | (_, "AshBurst") => Skip("on kills"),
        _ if q == "gift" => Skip("a gift to the player, not the fire"),
        _ => generic(text, more, r),
    }
}

/// "N% harder" with no condition in the sentence: x (1 + N% + More's N% a point past the first).
fn generic(text: &str, more: &str, r: i64) -> Fx {
    const CONDITIONS: [&str; 16] = ["elite", "boss", "behind", "above", "below", "while", "after", "when", "against", "within", "near", "first", "every", "dash", "kill", "still"];
    let low = text.to_lowercase();
    match percent_before(&low, "% harder") {
        Some(p) if !CONDITIONS.iter().any(|c| low.contains(c)) => Fx::Mul(1.0 + p + percent_before(&more.to_lowercase(), "% harder").unwrap_or(0.0) * (r - 1) as f64),
        Some(_) => Fx::Skip("conditional"),
        None if low.contains("farther") || low.contains("wider") || low.contains("bigger") || low.contains("reach") => Fx::None,
        None => Fx::Skip("not modelled"),
    }
}

/// The number right before `pat` in `s`, as a fraction.
fn percent_before(s: &str, pat: &str) -> Option<f64> {
    let end = s.find(pat)?;
    let start = s[..end].rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map(|i| i + 1).unwrap_or(0);
    s[start..end].parse::<f64>().ok().map(|p| p / 100.0)
}

/// Hits of a fire of `tree`'s sigil with the answers of `st` (`None`: no tree progress).
pub fn volley(sigil: &str, tree: Option<&SigilTreeRow>, st: Option<&SigilTreeState>) -> Volley {
    let (base, reach) = base_hits(sigil).unwrap_or((1.0, Reach::Area));
    let mut v = Volley { hits: base, reach, counted: Vec::new(), skipped: Vec::new() };
    let (Some(tree), Some(st)) = (tree, st) else { return v };
    let (taken, leaves) = ranks(st);
    let mut picks: Vec<(String, String, i64)> = taken.iter().map(|(q, (id, r))| (q.clone(), id.clone(), *r)).collect();
    for (q, n) in &leaves {
        if let Some(leaf) = tree.questions.iter().find(|x| x.key.eq_ignore_ascii_case(q)).and_then(|x| x.leaf.as_ref()) {
            picks.push((q.clone(), leaf.id.clone(), *n));
        }
    }
    // Hit counts first, then the shares that depend on them, then the factors.
    let mut mul = 1.0;
    let mut add = 0.0;
    let mut third = 0.0;
    for (q, id, r) in &picks {
        let ans = tree.answer(id);
        let (text, more) = ans.map(|a| (a.text.as_str(), a.more.as_str())).unwrap_or(("", ""));
        match effect(sigil, q, id, *r, text, more) {
            Fx::Hits(n) => {
                v.hits = n;
                v.counted.push(format!("{id} ({r}): {n} hits"));
            }
            Fx::Mul(f) => {
                mul *= f;
                v.counted.push(format!("{id} ({r}): x{f:.3}"));
            }
            Fx::Add(x) => {
                add += x;
                v.counted.push(format!("{id} ({r}): +{x:.2} hits"));
            }
            Fx::PerThird(s) => {
                third += s;
                v.counted.push(format!("{id} ({r}): +{s:.2} on every third hit"));
            }
            Fx::Skip(why) => v.skipped.push(format!("{id} ({why})")),
            Fx::None => {}
        }
    }
    v.hits = (v.hits + (v.hits / 3.0).floor() * third + add) * mul;
    v
}

/// One kind of minion standing with the player.
#[derive(Clone, Debug, Serialize)]
pub struct ArmyLine {
    pub row: String,
    pub count: i64,
    pub damage_scale: f64,
    pub attacks_per_sec: f64,
}

/// The army the oath's weapon attacks keep up: each attack's group (DT_MinionGroups), its empowered group
/// while the player holds the group's tag. Checked on the Atlantia saves: 2 Abomination, 2 Skeleton Archer,
/// 5 Skeleton Brute, 4 Skeleton Warrior in combat, the empowered groups of Bone Surge and Echoed Torment.
pub fn army(gd: &GameData2, attacks: &[&str], has_tag: impl Fn(&str) -> bool) -> Vec<ArmyLine> {
    let mut count: BTreeMap<String, i64> = BTreeMap::new();
    for a in attacks {
        if let Some(g) = gd.minion_groups.iter().find(|g| g.attack == *a) {
            let group = if !g.empowered.is_empty() && has_tag(&g.empowered_tag) { &g.empowered } else { &g.group };
            for (row, n) in group {
                *count.entry(row.clone()).or_insert(0) += n;
            }
        }
    }
    count
        .into_iter()
        .filter_map(|(row, n)| {
            let m = gd.minions.iter().find(|m| m.row == row)?;
            let mean = 0.5 * (m.interval.0 + m.interval.1);
            Some(ArmyLine { row, count: n, damage_scale: m.damage_scale, attacks_per_sec: if mean > 0.0 { 1.0 / mean } else { 0.0 } })
        })
        .collect()
}

/// Rune stacks Runelight's secondary attack spends: "up to 7 ... +15% damage each".
pub const RUNELIGHT_RUNES: f64 = 7.0;
pub const RUNELIGHT_PER_RUNE: f64 = 0.15;
pub const RUNELIGHT_TAG: &str = "EasyRPG.Items.Modifiers.Runelight";

/// Bloodlust (`Bloodlust.Base`): "Up to 100 stacks", +10 a copy of `ExtraStacks`. Draw Life: "+1.5% max health"
/// a Life stack, up to 100, "+0.05% maximum Health from Life stacks, for every 50" of a characteristic (MoreLife).
pub const BLOODLUST_TAG: &str = "EasyRPG.Items.Modifiers.Bloodlust.Base";
pub const BLOODLUST_EXTRA_TAG: &str = "EasyRPG.Items.Modifiers.Bloodlust.ExtraStacks";
pub const DRAW_LIFE_TAG: &str = "EasyRPG.Items.Modifiers.Bloodlust.DrawLife";
pub const BLOODLUST_MAX: i64 = 100;
pub const LIFE_PER_STACK: f64 = 0.015;
pub const MORE_LIFE_PER_50: f64 = 0.0005;

/// Rupture cards whose effect is a condition the Situation sets. R-PRISTINE (Unbroken): "+20% damage while your
/// health is above 90%. With all 4: above 75%." R-BANNER (Warlord's Banner): "While 3 or more of your minions are
/// alive, they and your Dragonling deal +15% damage ... With all 4: 2 minions are enough."
pub const PRISTINE_DAMAGE: f64 = 0.20;
pub const BANNER_DAMAGE: f64 = 0.15;
/// `Abilities.SummonMinion.DamageMultiplier` ("Summoned Minion damage bonus").
pub const MINION_DAMAGE_TAG: &str = "EasyRPG.Attributes.Abilities.SummonMinion.DamageMultiplier";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_before_reads_the_number() {
        assert_eq!(percent_before("blasts hit 6% harder.", "% harder"), Some(0.06));
        assert_eq!(percent_before("a planted ring hits 10% harder.", "% harder"), Some(0.10));
        assert_eq!(percent_before("nothing", "% harder"), None);
    }

    #[test]
    fn ranks_count_the_order() {
        let st: SigilTreeState = serde_json::from_value(serde_json::json!({
            "kills": 1,
            "answers": [{"key": "Shape", "value": "Conclave"}, {"key": "Call", "value": "TwinFire"}],
            "order": ["Shape", "Shape", "Shape", "Call", "Life.leaf", "Life.leaf"]
        }))
        .unwrap();
        let (taken, leaves) = ranks(&st);
        assert_eq!(taken["shape"], ("Conclave".to_string(), 3));
        assert_eq!(taken["call"], ("TwinFire".to_string(), 1));
        assert_eq!(leaves["life"], 2);
    }
}
