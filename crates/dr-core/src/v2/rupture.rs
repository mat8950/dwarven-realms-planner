//! Rupture enemies against a build: how hard a rupture's enemies hit and how much health they have, and from
//! there the highest rupture the build survives and the highest it clears in time.
//!
//! Read from the game code of build 27181205 (RVAs there, `research/patch-27085696/RUPTURE-27181205.md`):
//! - base damage of a rupture enemy, `CalculateRuptureEnemyBaseDamage` (0x5453d00): 1.024^R x (2R + 4);
//! - base health, `CalculateRuptureEnemyBaseHealth` (0x5453d40): 1.085^R x (10R + 5); the rupture subsystem
//!   (0x545af00) also multiplies it by a curve of R (0x54305b0, table 0x8ae3060, linear between its points) and by
//!   `DRBalanceEnemies.EndgameHealthFactor` from `EndgameFirstRupture` on;
//! - damage to the player, `CalculateRuptureEnemyDamageToPlayer` (0x5453d80): the base damage less the player's
//!   armor reduction **at the rupture's level** (0x4e593b0, Armor / (Armor + 200 + 30 R), capped);
//! - the rupture map (`UDRRuptureMapFlow`, check 0x5451870) flags a rupture whose base hit, after armor, is at
//!   least half the player's max health (DRPlayerCharacter +0x6a0, read as MaxHealth).
//!
//! Not in the code read here: each enemy's own multipliers (EliteDamageMultiplier, TraceDamageMultiplier and
//! the enemy's health multiplier sit on enemy blueprints), so a hit multiplier is an option.

use serde::{Deserialize, Serialize};

use super::assumptions as A;
use super::data::GameData2;
use super::stats::armor_reduction;

/// Highest rupture the search walks to.
pub const MAX_RUPTURE: i64 = 2000;

/// Enemy health curve by rupture (0x8ae3060): (rupture, factor), linear in between, 1 outside 1..=550.
const HEALTH_CURVE: [(i64, f64); 20] = [
    (1, 1.0),
    (2, 0.77),
    (3, 0.71),
    (4, 0.75),
    (5, 0.82),
    (6, 0.93),
    (7, 0.97),
    (8, 1.0),
    (18, 1.02),
    (36, 1.08),
    (53, 1.77),
    (89, 3.57),
    (129, 6.65),
    (174, 8.65),
    (224, 6.59),
    (274, 5.32),
    (288, 4.99),
    (350, 3.66),
    (500, 1.3),
    (550, 1.0),
];

/// Base damage of a rupture enemy's hit (0x5453d00).
pub fn enemy_damage(r: i64) -> f64 {
    let r = r as f64;
    1.024f64.powf(r) * (2.0 * r + 4.0)
}

/// Enemy health curve factor at rupture `r` (0x54305b0).
pub fn health_curve(r: i64) -> f64 {
    if r < 1 || r > HEALTH_CURVE[HEALTH_CURVE.len() - 1].0 {
        return 1.0;
    }
    for w in HEALTH_CURVE.windows(2) {
        let ((r0, f0), (r1, f1)) = (w[0], w[1]);
        if r == r0 {
            return f0;
        }
        if r < r1 {
            return f0 + (f1 - f0) * (r - r0) as f64 / (r1 - r0) as f64;
        }
    }
    HEALTH_CURVE[HEALTH_CURVE.len() - 1].1
}

/// Base health of a rupture enemy (subsystem 0x545af00): curve x endgame factor x 1.085^R x (10R + 5).
pub fn enemy_health(gd: &GameData2, r: i64) -> f64 {
    let first = gd.config_f64("DRBalanceEnemies", "EndgameFirstRupture").unwrap_or(f64::INFINITY);
    let endgame = if (r as f64) >= first { gd.config_f64("DRBalanceEnemies", "EndgameHealthFactor").unwrap_or(1.0) } else { 1.0 };
    let rf = r as f64;
    health_curve(r) * endgame * 1.085f64.powf(rf) * (10.0 * rf + 5.0)
}

/// What the rupture limits assume about the enemies; every field is the user's choice.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct RuptureOpts {
    /// Multiplier of an enemy hit over the base damage (an elite's or a strong attack's multiplier).
    pub hit_mult: f64,
    /// Hits the build must take without dying.
    pub hits: f64,
    /// Seconds the build may take to kill one enemy of base health with its damage total; `None`: the time the
    /// current build takes at the best rupture the save completed (`resolve`), else `DEFAULT_KILL_SECONDS`.
    pub kill_seconds: Option<f64>,
    /// Deepened fortune: the horde fights deeper and hits harder.
    pub deepened: bool,
    /// Stoneward (27229859 gift): one of the hits takes at most `A::STONEWARD_SHARE` of max health after armor.
    pub stoneward: bool,
}

impl Default for RuptureOpts {
    fn default() -> Self {
        RuptureOpts { hit_mult: 1.0, hits: 2.0, kill_seconds: None, deepened: false, stoneward: false }
    }
}

/// Time to kill when neither the user nor the save gives one.
pub const DEFAULT_KILL_SECONDS: f64 = 5.0;

impl RuptureOpts {
    pub fn seconds(&self) -> f64 {
        self.kill_seconds.unwrap_or(DEFAULT_KILL_SECONDS).max(0.0)
    }

    /// The options with a time to kill: the user's, or the one the current build `base` takes at the save's
    /// best rupture (so the current build clears exactly that rupture), or the default.
    pub fn resolve(&self, gd: &GameData2, base: &Defense, best: i64) -> RuptureOpts {
        let calibrated = (best > 0 && base.dps > 0.0).then(|| enemy_health(gd, best) / base.dps);
        RuptureOpts { kill_seconds: Some(self.kill_seconds.or(calibrated).unwrap_or(DEFAULT_KILL_SECONDS)), ..self.clone() }
    }
}

/// What a build brings to a rupture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Defense {
    pub max_health: f64,
    pub armor: f64,
    pub damage_reduction: f64,
    pub dps: f64,
}

/// The highest ruptures of a build, with the fraction of the next level (a rupture of 87.4 survives 87 and is
/// 40 % of the way to 88): the search compares them as numbers.
#[derive(Serialize, Clone, Debug, Default)]
pub struct RuptureLimit {
    /// Highest rupture where `hits` enemy hits (after armor at that rupture and damage reduction) do not kill.
    pub survive: f64,
    /// Highest rupture where one enemy of base health dies within `kill_seconds` (none when the damage is 0).
    pub kill: f64,
    /// The lower of the two.
    pub max: f64,
    /// First rupture the game's map flags: a base hit after armor takes half the max health or more.
    pub danger: i64,
}

/// One rupture level of the table.
#[derive(Serialize, Clone, Debug)]
pub struct RuptureRow {
    pub rupture: i64,
    /// Enemy hit after armor and damage reduction (hit multiplier and depth included).
    pub hit: f64,
    /// That hit over max health, in %.
    pub hit_pct: f64,
    pub armor_reduction: f64,
    pub enemy_health: f64,
    /// Seconds to kill one enemy of base health with the damage total.
    pub kill_seconds: f64,
}

/// Damage the build takes from one enemy hit at rupture `r`.
pub fn hit(r: i64, d: &Defense, o: &RuptureOpts) -> f64 {
    let (depth, harder) = if o.deepened { (A::DEEPENED_LEVELS, A::DEEPENED_DAMAGE) } else { (0, 0.0) };
    enemy_damage(r + depth) * (1.0 + harder) * o.hit_mult.max(0.0) * (1.0 - armor_reduction(d.armor, r)) * (1.0 - d.damage_reduction.clamp(0.0, 1.0))
}

/// Damage the build takes from `hits` enemy hits at rupture `r`: Stoneward caps the first one.
pub fn taken(r: i64, d: &Defense, o: &RuptureOpts) -> f64 {
    let h = hit(r, d, o);
    let hits = o.hits.max(1e-9);
    if !o.stoneward {
        return h * hits;
    }
    let first = h * hits.min(1.0);
    first.min(A::STONEWARD_SHARE * d.max_health) + h * (hits - 1.0).max(0.0)
}

/// Highest `r` with `f(r) <= cap` for an `f` rising with `r`, plus the fraction of the way to the next one.
fn last_under(cap: f64, f: impl Fn(i64) -> f64) -> f64 {
    if !(cap > 0.0) || f(1) > cap {
        return 0.0;
    }
    let (mut lo, mut hi) = (1, MAX_RUPTURE);
    if f(hi) <= cap {
        return hi as f64;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if f(mid) <= cap {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (a, b) = (f(lo), f(hi));
    lo as f64 + if b > a { ((cap - a) / (b - a)).clamp(0.0, 0.999) } else { 0.0 }
}

pub fn limits(gd: &GameData2, d: &Defense, o: &RuptureOpts) -> RuptureLimit {
    let survive = last_under(d.max_health, |r| taken(r, d, o));
    let kill = if d.dps > 0.0 { last_under(d.dps * o.seconds(), |r| enemy_health(gd, r)) } else { 0.0 };
    let base = RuptureOpts { hit_mult: 1.0, hits: 1.0, ..RuptureOpts::default() };
    let no_dr = Defense { damage_reduction: 0.0, ..*d };
    let danger = last_under(d.max_health * 0.5, |r| hit(r, &no_dr, &base) + 1e-9).floor() as i64 + 1;
    RuptureLimit { survive, kill, max: survive.min(kill), danger }
}

/// Rows every 25 ruptures up to past the build's limits, plus the limits themselves.
pub fn table(gd: &GameData2, d: &Defense, o: &RuptureOpts, lim: &RuptureLimit) -> Vec<RuptureRow> {
    let top = ((lim.survive.max(lim.kill).max(lim.danger as f64) / 25.0).ceil() as i64 + 1) * 25;
    let mut rs: Vec<i64> = (1..=top.min(MAX_RUPTURE) / 25).map(|i| i * 25).collect();
    for x in [lim.survive.floor() as i64, lim.kill.floor() as i64, lim.danger] {
        if x >= 1 {
            rs.push(x);
        }
    }
    rs.sort_unstable();
    rs.dedup();
    rs.into_iter()
        .map(|r| {
            let h = hit(r, d, o);
            let hp = enemy_health(gd, r);
            RuptureRow {
                rupture: r,
                hit: h,
                hit_pct: if d.max_health > 0.0 { 100.0 * h / d.max_health } else { 0.0 },
                armor_reduction: armor_reduction(d.armor, r),
                enemy_health: hp,
                kill_seconds: if d.dps > 0.0 { hp / d.dps } else { f64::INFINITY },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_formulas_match_the_code() {
        assert!((enemy_damage(0) - 4.0).abs() < 1e-12);
        assert!((enemy_damage(10) - 1.024f64.powi(10) * 24.0).abs() < 1e-9);
        assert_eq!(health_curve(1), 1.0);
        assert_eq!(health_curve(174), 8.65);
        assert!((health_curve(20) - (1.02 + 0.06 * 2.0 / 18.0)).abs() < 1e-12);
        assert_eq!(health_curve(551), 1.0);
        assert_eq!(health_curve(0), 1.0);
    }

    #[test]
    fn limits_rise_with_health_and_damage() {
        let gd = GameData2::for_tests();
        let o = RuptureOpts::default();
        let d = Defense { max_health: 2000.0, armor: 500.0, damage_reduction: 0.2, dps: 10_000.0 };
        let a = limits(&gd, &d, &o);
        let b = limits(&gd, &Defense { max_health: 4000.0, ..d }, &o);
        let c = limits(&gd, &Defense { dps: 20_000.0, ..d }, &o);
        assert!(a.survive > 0.0 && b.survive > a.survive);
        assert!(c.kill > a.kill);
        assert_eq!(a.max, a.survive.min(a.kill));
        // The survive limit is where `hits` hits reach max health.
        let r = a.survive.floor() as i64;
        assert!(2.0 * hit(r, &d, &o) <= 2000.0 && 2.0 * hit(r + 1, &d, &o) > 2000.0);
        // The map flag: half the max health from one base hit after armor, damage reduction not counted.
        let base = RuptureOpts { hit_mult: 1.0, hits: 1.0, ..Default::default() };
        let nd = Defense { damage_reduction: 0.0, ..d };
        assert!(hit(a.danger, &nd, &base) >= 1000.0 && hit(a.danger - 1, &nd, &base) < 1000.0);
    }

    #[test]
    fn calibrated_time_clears_the_best_rupture() {
        let gd = GameData2::for_tests();
        let d = Defense { max_health: 1e12, armor: 0.0, damage_reduction: 0.0, dps: 50_000.0 };
        let o = RuptureOpts::default().resolve(&gd, &d, 60);
        assert!((limits(&gd, &d, &o).kill - 60.0).abs() < 1e-6);
        assert_eq!(RuptureOpts { kill_seconds: Some(3.0), ..Default::default() }.resolve(&gd, &d, 60).kill_seconds, Some(3.0));
        assert_eq!(RuptureOpts::default().resolve(&gd, &d, 0).kill_seconds, Some(DEFAULT_KILL_SECONDS));
    }

    #[test]
    fn stoneward_caps_the_first_hit() {
        let d = Defense { max_health: 1000.0, armor: 0.0, damage_reduction: 0.0, dps: 0.0 };
        let o = RuptureOpts { hits: 2.0, ..Default::default() };
        let w = RuptureOpts { stoneward: true, ..o.clone() };
        let h = hit(60, &d, &o);
        assert!((taken(60, &d, &o) - 2.0 * h).abs() < 1e-9);
        assert!((taken(60, &d, &w) - (h.min(200.0) + h)).abs() < 1e-9);
        assert!(limits(&GameData2::for_tests(), &d, &w).survive > limits(&GameData2::for_tests(), &d, &o).survive);
    }
}
