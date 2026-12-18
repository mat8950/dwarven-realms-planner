//! Damage per second of a build: the oath's primary and secondary weapon attacks, the basic attack and both
//! sigils, on normal enemies and on elites/bosses. Hit formulas are the confirmed ones of FORMULES 7-8; timings,
//! charge and rotation rest on `assumptions.rs`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::assumptions as A;
use super::combat::{self, ArmyLine, Volley};
use super::data::{AttackRow, GameData2, OathNodeRow, OathRow, SigilRow};
use super::save::OathState;
use super::stats::Stats2;

/// The active oath of a build: its tree and the character's ranks and choices in it.
pub struct OathView<'a> {
    pub tree: &'a OathRow,
    pub state: &'a OathState,
}

impl<'a> OathView<'a> {
    /// Ranks of a node; the save writes some keys in another case than the table (`Q` for `q`).
    pub fn rank(&self, node: &str) -> i64 {
        self.state.ranks.iter().find(|(k, _)| k.eq_ignore_ascii_case(node)).map(|(_, v)| *v).unwrap_or(0)
    }

    pub fn choice(&self, node: &str) -> Option<&'a str> {
        self.state.choices.iter().find(|(k, _)| k.eq_ignore_ascii_case(node)).map(|(_, v)| v.as_str())
    }

    /// A node counts as learned with ranks, a choice, as a free node, or when a ranked node stands on it. The
    /// save lists the free `q` with its rank, so an attack node without a rank is not learned, even when
    /// `rpow`/`rflow` (which require nothing) have ranks: those only add their stats.
    pub fn learned(&self, node: &OathNodeRow) -> bool {
        let ranked = |n: &&OathNodeRow| self.rank(&n.id) > 0;
        node.free
            || self.rank(&node.id) > 0
            || self.choice(&node.id).is_some()
            || self.tree.nodes.iter().filter(ranked).any(|n| n.requires.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(&node.id)))
    }

    fn slot_node(&self, kind: &str, slot: &str) -> Option<&'a OathNodeRow> {
        self.tree.nodes.iter().find(|n| n.kind == kind && n.slot == slot)
    }

    /// Chosen option of a learned attack or sigil node of a slot (`Primary`, `Secondary`).
    pub fn pick(&self, kind: &str, slot: &str) -> Option<String> {
        self.slot_node(kind, slot).filter(|n| self.learned(n)).and_then(|n| self.option(n))
    }

    /// The node's choice, or its only option.
    fn option(&self, n: &OathNodeRow) -> Option<String> {
        let options = if n.kind == "Attack" { &n.attack_options } else { &n.sigil_options };
        self.choice(&n.id).map(str::to_string).or_else(|| (options.len() == 1).then(|| options[0].clone()))
    }

    /// Attack nodes not learned although their line's stat nodes have ranks (`r` unlearned, `rpow` ranked).
    pub fn idle_lines(&self) -> Vec<&'a OathNodeRow> {
        let tree: &'a OathRow = self.tree;
        tree.nodes.iter().filter(|a| a.kind == "Attack" && !self.learned(a) && tree.nodes.iter().any(|n| n.kind == "Stat" && n.slot == a.slot && self.rank(&n.id) > 0)).collect()
    }

    /// Every node at full rank: Oath Mastery (and Paragon) run only then.
    pub fn full(&self) -> bool {
        self.tree.nodes.iter().all(|n| n.free || self.rank(&n.id) >= n.ranks)
    }

    /// Attribute sources of the oath's node effects x ranks (DRSubclassNodeEffect).
    pub fn tags(&self, gd: &GameData2) -> Vec<(String, f64)> {
        let mut out = Vec::new();
        for n in &self.tree.nodes {
            // A free node is learned with the oath, ranked in the state or not: since build 27181205 the `q` node
            // carries the stance bonuses (+10 % max health, energy regeneration, boss damage); before it had none.
            let r = if n.free { self.rank(&n.id).max(1) } else { self.rank(&n.id) };
            if r <= 0 {
                continue;
            }
            for e in &n.effects {
                let v = e.per_rank * r as f64;
                // Attack effects go to the bonus tags of the attack of the node's slot, learned or not.
                let attack = || self.slot_node("Attack", &n.slot).and_then(|a| self.option(a)).and_then(|id| gd.attack(&id));
                match e.target.as_str() {
                    "Tag" => out.push((e.tag.clone(), v)),
                    "AttackDamageBonus" => out.extend(attack().map(|a| (a.damage_bonus_tag.clone(), v))),
                    "AttackEnergy" => out.extend(attack().map(|a| (a.energy_reduction_tag.clone(), v))),
                    "SigilsDamage" => out.push((A::SIGILS_DAMAGE_TAG.to_string(), v)),
                    "ChosenModifier" => out.extend(self.choice(&n.id).map(|t| (t.to_string(), v))),
                    _ => {}
                }
            }
        }
        out
    }
}

/// Card effects the game applies in its rules rather than as attributes (assumed values of their texts).
#[derive(Clone, Debug, Default, Serialize)]
pub struct CardEffects {
    /// Multiplier on every hit.
    pub more: f64,
    /// Multiplier on critical hits.
    pub crit_more: f64,
    /// Multiplier on hits against elites and bosses.
    pub boss_more: f64,
    /// Multiplier on hits of the primary sigil's element.
    pub element_more: f64,
}

pub fn card_effects(gd: &GameData2, cards: &BTreeMap<String, i64>) -> CardEffects {
    let n = |id: &str| cards.get(id).copied().unwrap_or(0).max(0) as f64;
    let full = |id: &str| gd.skill("DT_RuptureCards", id).is_some_and(|c| c.max_level > 0 && n(id) >= c.max_level as f64);
    let fullhouse: f64 =
        cards.iter().filter(|(id, c)| **c > 0 && gd.skill("DT_RuptureCards", id).is_some_and(|r| r.kind == "Common" || r.kind == "Rare")).map(|(id, _)| if full(id) { 2.0 } else { 1.0 }).sum();
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    CardEffects {
        more: (1.0 + A::CARD_EDGE_DAMAGE * n("C-EDGE"))
            * (1.0 + A::CARD_MARK_DAMAGE * n("M-DMG"))
            * (1.0 + A::CARD_DICE_AVERAGE * n("L-DICE").min(1.0))
            * (1.0 + A::CARD_TIDE_AVERAGE * n("L-TIDE").min(1.0))
            * (1.0 + A::CARD_ECHO_AVERAGE * n("L-ECHO").min(1.0))
            * (1.0 + A::CARD_FULLHOUSE_PER_CARD * fullhouse * n("L-FULLHOUSE").min(1.0)),
        crit_more: (1.0 + A::CARD_CRUEL_CRIT * n("C-CRUEL")) * (1.0 + A::CARD_MARK_CRIT * n("M-CRIT")) * (1.0 + A::CARD_KEEN_SET_CRIT * flag(full("C-KEEN"))),
        boss_more: (1.0 + A::CARD_CRUEL_SET_BOSS * flag(full("C-CRUEL"))) * (1.0 + A::CARD_PREY_BOSS * n("R-PREY").min(1.0)),
        element_more: 1.0 + A::CARD_ATTUNE_ELEMENT * n("C-ATTUNE"),
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AttackDps2 {
    pub id: String,
    pub name: String,
    /// `primary`, `secondary` or `basic`.
    pub slot: String,
    pub damage_mult: f64,
    /// `OathCastScale` of the attack row (1 for the basic attack).
    pub oath_cast_scale: f64,
    /// Attack damage bonus (`WeaponAttackBonus.<X>.Damage`: tree, oath Power nodes).
    pub bonus: f64,
    /// Energy per cast after reductions.
    pub energy: f64,
    /// Seconds per cast (or per basic swing) with attack speed.
    pub cast_time: f64,
    /// Average hit, crits included (normal enemy / elite or boss).
    pub hit: f64,
    pub hit_boss: f64,
    /// Damage of oath hooks per cast (spawned attacks: Falling Blade, planted swords...).
    pub extra: f64,
    pub extra_boss: f64,
    /// Dark Orbit's part of `extra` before its cap of 3 orbits (applied once the cast rate is known).
    #[serde(skip)]
    pub orbit: f64,
    pub casts_per_sec: f64,
    pub dps: f64,
    pub dps_boss: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SigilDps {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub element: String,
    /// Skill multiplier (FORMULES 8), before the final x2, of a fire on a basic swing (`SigilDamageMultiplier` 1).
    pub skill_mult: f64,
    pub crit_chance: f64,
    pub crit_mult: f64,
    /// `SigilBaseScale` (DRBalanceSigils, 1 when absent).
    pub base_scale: f64,
    /// Average hit of a fire on a basic swing, and on the linked attack (normal enemy / elite or boss).
    pub hit: f64,
    pub hit_boss: f64,
    pub hit_linked: f64,
    pub hit_linked_boss: f64,
    /// Hits a fire lands on one enemy (DT_SigilTrees texts and answers), and on the Situation's targets.
    pub hits_per_fire: f64,
    pub hits_on_targets: f64,
    /// Charge a fire needs (CHARGE-27112094 table).
    pub charges_needed: f64,
    /// Charge the rotation brings per second.
    pub charges_per_sec: f64,
    /// Fires per second: in all, on the linked attack, on basic swings, on the other attack (Mastery cross charge).
    pub fires_per_sec: f64,
    pub fires_linked_per_sec: f64,
    pub fires_basic_per_sec: f64,
    pub fires_cross_per_sec: f64,
    /// Fire ceiling per second (DRBalanceChargeGates), when the build has one.
    pub ceiling_per_sec: Option<f64>,
    pub dps: f64,
    pub dps_boss: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct MinionDps {
    pub row: String,
    pub count: i64,
    pub damage_scale: f64,
    pub attacks_per_sec: f64,
    /// One minion attack (the player's hit x DamageScale x minion bonuses).
    pub hit: f64,
    pub dps: f64,
    pub dps_boss: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Dps2 {
    pub attacks: Vec<AttackDps2>,
    pub basic: AttackDps2,
    pub sigils: Vec<SigilDps>,
    /// The army the attacks keep up (DT_MinionGroups), each line's damage per second.
    pub minions: Vec<MinionDps>,
    /// Other procs (Stormheart's crackle), each line's damage per second.
    pub procs: Vec<MinionDps>,
    /// Weapon hit of the player (Flat x More x (1 + Choice) x (1 + Endless), average crit), what attacks multiply.
    pub player_hit: f64,
    /// Rotation: share of the time spent in weapon attacks and in basic swings.
    pub attack_time_share: f64,
    pub basic_share: f64,
    pub total: f64,
    pub total_boss: f64,
}

pub struct DpsInput<'a> {
    pub stats: &'a Stats2,
    pub oath: Option<OathView<'a>>,
    pub cards: CardEffects,
    /// Oath Mastery level of a full tree (0 otherwise).
    pub mastery: i64,
    /// Stance in play: its basic combo.
    pub stance: u8,
    /// Where the hits land, for the distance bonuses.
    pub distance: Distance,
    /// Sigil tree kits that change charge or fire, by sigil id.
    pub kits: BTreeMap<String, SigilKits>,
    /// Hits of a fire by sigil id (a sigil missing: its default hits).
    pub volleys: BTreeMap<String, Volley>,
    /// Enemies in a sigil's reach (at least 1).
    pub targets: f64,
    /// Minions standing, and the multiplier on their damage (Warlord's Banner).
    pub army: Vec<ArmyLine>,
    pub minion_more: f64,
    /// Oathword rules woken by the worn items (DT_Oathwords `Rule`).
    pub oathwords: Vec<String>,
    /// Health above 80 % (Hale Oath) and 90 % (Unbroken), from the Situation.
    pub high_health: bool,
    /// Attacks a sigil fire boosts by Sigil Surge (R-SURGE): 0 without the card, 1, or 2 with all 4.
    pub surge: u8,
}

/// Where a hit lands for `DistanceProcsDamage_Near` (within 5 m) and `DistanceProcsDamage` (past 6 m): a
/// situation of the build, neither by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Distance {
    #[default]
    Neither,
    Near,
    Far,
}

/// Ranks of the sigil tree answers whose kit the charge code reads (0x4cfceb0; 0 when not taken).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct SigilKits {
    /// QuickFire (kind 5): fewer charges needed.
    pub quick_fire: i64,
    /// StoredFire (kind 4): twice the charges, both fires go off together and hit harder.
    pub stored_fire: i64,
}

impl SigilKits {
    /// Factor on the charges a fire needs (0x4c44220): QuickFire 1 - min(0.06 + 0.03 (r - 1), 0.12)
    /// (0x4d13850), StoredFire x2 (0x4d1a5d0).
    pub fn needed(&self) -> f64 {
        let quick = if self.quick_fire > 0 { 1.0 - (0.06 + 0.03 * (self.quick_fire - 1) as f64).min(0.12) } else { 1.0 };
        let stored = if self.stored_fire > 0 { 2.0 } else { 1.0 };
        quick * stored
    }

    /// Factor on a fire's damage: StoredFire 1 + 0.08 (r - 1) (0x4d1a5a0), and its two stored fires going off
    /// together (the extra call 0x4c48270 after the fire, read as the second fire: "Both go off together").
    pub fn fire(&self) -> f64 {
        if self.stored_fire > 0 { 2.0 * (1.0 + 0.08 * (self.stored_fire - 1) as f64) } else { 1.0 }
    }
}

/// Seconds a weapon attack animation takes: v1's model, `finish / (rate x (play rate + attack speed))`.
fn cast_time(gd: &GameData2, anim: &str, play_rate: f64, speed: f64, notes: &mut Vec<String>) -> f64 {
    let rate = play_rate + speed;
    match gd.anim(anim) {
        Some(t) if t.finish > 0.0 => t.finish / (t.rate.max(1e-6) * rate.max(1e-6)),
        _ => {
            notes.push(format!("No timing for {anim}: {} s at play rate 1", A::DEFAULT_ATTACK_SECONDS));
            A::DEFAULT_ATTACK_SECONDS / rate.max(1e-6)
        }
    }
}

/// Average seconds per swing of the stance's basic combo (each swing waits for the previous one's continue
/// window), with attack speed.
fn basic_swing(gd: &GameData2, stance: u8, speed: f64, notes: &mut Vec<String>) -> f64 {
    match gd.combos.get(&stance) {
        Some(steps) => steps.iter().map(|s| s.time / (s.rate * (s.play_rate + if s.attack_speed { speed } else { 0.0 })).max(1e-6)).sum::<f64>() / steps.len() as f64,
        None => {
            notes.push(format!("No basic combo for this stance: {} s a swing at attack speed 0", A::DEFAULT_BASIC_SWING_SECONDS));
            A::DEFAULT_BASIC_SWING_SECONDS / (1.0 + speed)
        }
    }
}

pub fn compute(gd: &GameData2, inp: &DpsInput, notes: &mut Vec<String>) -> Dps2 {
    let st = inp.stats;
    let (gr, d) = (&st.groups, &st.derived);
    let g = |t: &str| st.attributes.get(t).copied().unwrap_or(0.0);
    let cards = &inp.cards;
    let speed = d.attack_speed;
    let crit_p = d.crit_chance;
    // Distance bonuses (0x4c76480 near, 0x4c76040 far): + 0.5 x tag to the hit's DamageMultiplier, so to the
    // attack's damage and to the SigilDamageMultiplier of the fire it triggers, basic swings included.
    let distance = A::DISTANCE_DAMAGE_MULT
        * match inp.distance {
            Distance::Neither => 0.0,
            Distance::Near => g(A::DISTANCE_NEAR_TAG),
            Distance::Far => g(A::DISTANCE_FAR_TAG),
        };
    // Expected crit factor; native crit cards and Forged CriticalDamage multiply only the critical hits.
    let crit = 1.0 + crit_p * ((1.0 + gr.crit_damage) * (1.0 + gr.forged_crit) * cards.crit_more - 1.0);
    // Physical base (0x4ddeec0): Flat x More x (1 + Forged AttackDamage) x (1 + Choice) x (1 + Endless).
    let player_hit = gr.flat * gr.more_attack * (1.0 + gr.forged_attack) * (1.0 + gr.choice) * (1.0 + gr.endless) * crit * cards.more;
    let boss = d.boss_mult * cards.boss_more;

    let attack_rows: Vec<(&str, &AttackRow)> = ["Primary", "Secondary"]
        .iter()
        .filter_map(|slot| {
            let id = inp.oath.as_ref()?.pick("Attack", slot)?;
            Some((*slot, gd.attack(&id)?))
        })
        .collect();
    let mut attacks: Vec<AttackDps2> = attack_rows
        .iter()
        .map(|(slot, a)| {
            let bonus = g(&a.damage_bonus_tag);
            let cost = (a.energy + g(&a.energy_reduction_tag)).max(0.0) * (1.0 - g("EasyRPG.Attributes.Base.AttackEnergyCostReduction%")).clamp(0.0, 1.0);
            // SetupAttack (0x4c83b30, NATIVE-27181205 3.3): AttackBaseDamage = DM x roll x SB x OathCastScale, then
            // the impact multiplies it by DM' = DM + the distance terms, so DM counts twice (the tooltip path
            // 0x4c4f7b0 does the same). SB: Heavy Hand Pact on the secondary attack.
            let heavy_hand = if *slot == "Secondary" { HEAVY_HAND_MORE.powi(copies(g(HEAVY_HAND_TAG))) } else { 1.0 };
            // Runelight: the secondary attack spends the runes the hits lit, +15 % each, 7 at most (taken full).
            let runelight = if *slot == "Secondary" && g(combat::RUNELIGHT_TAG) > 0.0 { 1.0 + combat::RUNELIGHT_PER_RUNE * combat::RUNELIGHT_RUNES } else { 1.0 };
            let hit = player_hit * a.damage_mult * (a.damage_mult + distance) * a.oath_cast_scale * heavy_hand * runelight * (1.0 + bonus) * A::HITS_PER_CAST;
            let orbit = inp.oath.as_ref().map(|o| combat::dark_orbit(gd, o, &a.id, hit)).unwrap_or(0.0);
            let extra = inp.oath.as_ref().map(|o| hook_damage(gd, o, &a.id, player_hit, hit)).unwrap_or(0.0) + orbit;
            AttackDps2 {
                id: a.id.clone(),
                name: a.name.clone(),
                slot: slot.to_lowercase(),
                damage_mult: a.damage_mult,
                oath_cast_scale: a.oath_cast_scale,
                bonus,
                energy: cost,
                cast_time: cast_time(gd, &a.anim, a.play_rate, if a.affected_by_attack_speed { speed } else { 0.0 }, notes),
                hit,
                hit_boss: hit * boss,
                extra,
                extra_boss: extra * boss,
                orbit,
                ..Default::default()
            }
        })
        .collect();

    let basic_mult = inp.oath.as_ref().map(|o| o.tree.basic_attack_multiplier).filter(|m| *m > 0.0).unwrap_or(1.0);
    let swing = basic_swing(gd, inp.stance, speed, notes);
    let basic_hit = player_hit * (basic_mult + distance) * A::HITS_PER_CAST;
    let mut basic = AttackDps2 {
        id: inp.oath.as_ref().map(|o| o.tree.basic_attack.clone()).unwrap_or_default(),
        name: "Basic attack".into(),
        slot: "basic".into(),
        damage_mult: basic_mult,
        oath_cast_scale: 1.0,
        cast_time: swing,
        hit: basic_hit,
        hit_boss: basic_hit * boss,
        ..Default::default()
    };

    // Sigils (CHARGE-27112094 Q3, confirmed): a cast charges once, on its first hit. A basic swing gives 0.5 to
    // each sigil, an attack 1 x its charge (AttackChargeScale, or ChargePerAttackSecond x its seconds since
    // 27444596) to its own line's sigil and its Mastery share of it to the other;
    // charge speed multiplies the gain, its bonus capped at +100 % (the excess becomes sigil damage).
    let ow = |r: &str| inp.oathwords.iter().any(|o| o == r);
    // Hale Oath: "Above 80% health, your sigils charge 20% faster" (taken into the charge speed and its cap).
    let hale = if ow("HaleOath") && inp.high_health { 0.2 } else { 0.0 };
    let charge_factor = 1.0 + (d.sigil_charge_speed + hale).clamp(0.0, 1.0);
    // Oathword charges a cast adds to both sigils (not scaled by charge speed, inferred): Thane's Verdict "Critical
    // hits give your sigils 1 extra charge (once an attack)", Anvil Cadence "Every fifth attack that hits gives
    // your sigils 2 extra charges", Brawler's Due within 3 m and Steady Aim beyond 8 m "1 extra charge (once an
    // attack)" under the Situation's distance.
    let extra_charge = if ow("ThanesVerdict") { crit_p.clamp(0.0, 1.0) } else { 0.0 }
        + if ow("AnvilCadence") { 2.0 / 5.0 } else { 0.0 }
        + if ow("BrawlersDue") && inp.distance == Distance::Near { 1.0 } else { 0.0 }
        + if ow("SteadyAim") && inp.distance == Distance::Far { 1.0 } else { 0.0 };
    let cross = (gd.mastery.as_ref().map(|m| m.cross_charge_per_level).unwrap_or(CROSS_CHARGE_PER_MASTERY) * inp.mastery as f64).clamp(0.0, 1.0);
    let primary_element = inp.oath.as_ref().and_then(|o| o.pick("Sigil", "Primary")).and_then(|id| gd.sigil(&id)).map(|s| s.element.clone());
    let linked_mult = |slot: &str| attacks.iter().find(|a| a.slot == slot.to_lowercase()).map(|a| a.damage_mult).unwrap_or(1.0) + distance;
    let mut sigils: Vec<(SigilDps, SigilUnit)> = ["Primary", "Secondary"]
        .iter()
        .filter_map(|slot| {
            let sigil = gd.sigil(&inp.oath.as_ref()?.pick("Sigil", slot)?)?;
            let element_more = if primary_element.as_deref() == Some(sigil.element.as_str()) { cards.element_more } else { 1.0 };
            let kits = inp.kits.get(&sigil.id).copied().unwrap_or_default();
            let (mut s, mut unit) = sigil_hit(st, sigil, slot, cards, element_more, gd.sigil_balance.base_scale(&sigil.id));
            unit.per_first *= kits.fire();
            s.hit = unit.hit(1.0 + distance);
            s.hit_boss = s.hit * unit.boss;
            s.hit_linked = unit.hit(linked_mult(slot));
            s.hit_linked_boss = s.hit_linked * unit.boss;
            let v = inp.volleys.get(&sigil.id).cloned().unwrap_or_else(|| combat::volley(&sigil.id, None, None));
            s.hits_per_fire = v.hits;
            s.hits_on_targets = v.on(inp.targets);
            // Rapid Rite: "Your sigils need 20% fewer charges".
            s.charges_needed = charges_needed(&sigil.id) * kits.needed() * if ow("RapidRite") { 0.8 } else { 1.0 };
            s.ceiling_per_sec = gd.charge_gates.ceiling(&sigil.id).map(|c| c / FIRE_CEILING_WINDOW_SECONDS);
            Some((s, unit))
        })
        .collect();
    // Charge of an attack (0x4c46820): `ChargePerAttackSecond` x its seconds since 27444596, its
    // AttackChargeScale before.
    let charge_scale = |action: &str| {
        attack_rows
            .iter()
            .zip(&attacks)
            .find(|((slot, _), _)| slot.to_lowercase() == action)
            .map(|((_, a), dps)| gd.sigil_balance.attack_charge(&a.id, dps.cast_time))
            .unwrap_or(1.0)
    };
    let charges = |action: &str, sigil: &str| -> f64 {
        charge_factor
            * match action {
                "basic" => BASIC_CHARGE,
                a if a == sigil => LINKED_CHARGE * charge_scale(a),
                a => cross * charge_scale(a),
            }
            + extra_charge
    };

    let warband = 1.0 + combat::WARBAND_DAMAGE * copies(g(combat::WARBAND_TAG)) as f64;
    let minion_bonus = (1.0 + g(combat::MINION_DAMAGE_TAG)) * warband * inp.minion_more;
    // Minions an attack's end summons (Ossuary): the rotation counts them as their own variable, a stay's damage
    // each, at most one stay per cast and MaxActive / Seconds stays per second.
    let summons = summons(gd, inp, &attacks, player_hit, minion_bonus);
    let mut bonuses: Vec<Bonus> = summons
        .iter()
        .map(|s| Bonus { action: s.attack, per_use: s.per_cast, cap: if s.seconds > 0.0 { s.max / s.seconds } else { 0.0 }, value: s.seconds * s.attacks_per_sec * s.hit })
        .collect();
    // Holy Cross: ticks of 30 % of God's Wrath's hit, 4 a cast, one cross at a time (2 ticks a second).
    let mut cross: Option<(usize, f64)> = None;
    if let Some(oath) = &inp.oath {
        let learned = oath.tree.nodes.iter().any(|n| format!("{}.{}", oath.tree.id, n.id) == combat::HOLY_CROSS_HOOK && oath.rank(&n.id) > 0);
        for e in gd.hooks.get(combat::HOLY_CROSS_HOOK).into_iter().flatten().filter(|_| learned) {
            if let Some(i) = attacks.iter().position(|a| e.attack_rows.iter().any(|r| r.eq_ignore_ascii_case(&a.id))) {
                let tick = e.fixed_multiplier * attacks[i].hit;
                bonuses.push(Bonus { action: i, per_use: combat::HOLY_CROSS_TICKS, cap: combat::HOLY_CROSS_TICKS_PER_SEC, value: tick });
                cross = Some((bonuses.len() - 1, tick));
            }
        }
    }
    // Rotation: the cast rates of the attacks and basic swings, and the fires each of them triggers, that
    // maximise damage within the time and the energy regeneration. Actions: the attacks, then the basic swing.
    let mut actions: Vec<Action> = attacks.iter().map(|a| Action { time: a.cast_time, cost: a.energy, value: a.hit + a.extra }).collect();
    actions.push(Action { time: swing, cost: 0.0, value: basic_hit });
    let slots: Vec<String> = attacks.iter().map(|a| a.slot.clone()).chain(["basic".to_string()]).collect();
    // `SigilDamageMultiplier` of a fire by the action that triggers it: the attack's multiplier, 1 for a swing,
    // each with the distance bonus.
    let trigger_mult: Vec<f64> = attacks.iter().map(|a| a.damage_mult).chain([1.0]).map(|m| m + distance).collect();
    let lines: Vec<SigilLine> = sigils
        .iter()
        .map(|(s, unit)| SigilLine {
            needed: s.charges_needed,
            charges: slots.iter().map(|a| charges(a, &s.slot)).collect(),
            fire_value: trigger_mult.iter().map(|m| unit.hit(*m) * s.hits_on_targets).collect(),
            ceiling: s.ceiling_per_sec,
        })
        .collect();
    let plan = best_rotation(&actions, &lines, &bonuses, d.energy_regen);
    for (a, r) in attacks.iter_mut().zip(&plan.rates) {
        // Dark Orbit: at most 3 orbits stand, each 4 s: past 0.75 casts/s the newest replace the oldest.
        let orbits = r * combat::DARK_ORBIT_SECONDS;
        if a.orbit > 0.0 && orbits > combat::DARK_ORBIT_MAX as f64 {
            let cut = a.orbit * (1.0 - combat::DARK_ORBIT_MAX as f64 / orbits);
            let boss_share = if a.extra > 0.0 { a.extra_boss / a.extra } else { 1.0 };
            a.extra -= cut;
            a.extra_boss -= cut * boss_share;
        }
        a.casts_per_sec = *r;
        a.dps = r * (a.hit + a.extra);
        a.dps_boss = r * (a.hit_boss + a.extra_boss);
    }
    let basic_rate = plan.rates[attacks.len()];
    basic.casts_per_sec = basic_rate;
    basic.dps = basic_rate * basic.hit;
    basic.dps_boss = basic_rate * basic.hit_boss;
    for (((s, unit), line), fires) in sigils.iter_mut().zip(&lines).zip(&plan.fires) {
        s.charges_per_sec = line.charges.iter().zip(&plan.rates).map(|(c, r)| c * r).sum();
        for (k, f) in fires.iter().enumerate() {
            match slots[k].as_str() {
                "basic" => s.fires_basic_per_sec += f,
                a if a == s.slot => s.fires_linked_per_sec += f,
                _ => s.fires_cross_per_sec += f,
            }
        }
        s.fires_per_sec = fires.iter().sum();
        s.dps = fires.iter().zip(&line.fire_value).map(|(f, v)| f * v).sum();
        s.dps_boss = s.dps * unit.boss;
    }
    let mut sigils: Vec<SigilDps> = sigils.into_iter().map(|(s, _)| s).collect();
    // Sigil Surge (R-SURGE): each fire boosts the next 1 (2) attacks, basic swings included, by +25 %. The share of
    // boosted actions is fires x attacks per fire over the actions per second, at most all of them. It is applied
    // after the rotation, which does not chase it.
    if inp.surge > 0 {
        let fires: f64 = sigils.iter().map(|s| s.fires_per_sec).sum();
        let actions: f64 = attacks.iter().map(|a| a.casts_per_sec).sum::<f64>() + basic.casts_per_sec;
        if actions > 0.0 {
            let share = (fires * inp.surge as f64 / actions).min(1.0);
            let more = 1.0 + combat::SURGE_DAMAGE * share;
            for a in attacks.iter_mut() {
                a.dps *= more;
                a.dps_boss *= more;
            }
            basic.dps *= more;
            basic.dps_boss *= more;
            notes.push(format!("Sigil Surge: {:.0} % of the attacks and swings follow a sigil fire (+25 %): x{more:.3} on their damage.", share * 100.0));
        }
    }
    // The army (DT_MinionInfo): one attack every mean AttackInterval, the player's hit x DamageScale (the
    // minion's base damage, GetMinionBaseDamage, is not traced: the player's hit inferred).
    // Summon sigils (Zelkor's mages, dragons, wolves): Warband and Warlord's Banner raise them too.
    let summon_more = warband * inp.minion_more;
    if summon_more != 1.0 {
        for s in sigils.iter_mut().filter(|s| combat::SUMMON_SIGILS.contains(&s.id.as_str())) {
            s.dps *= summon_more;
            s.dps_boss *= summon_more;
            notes.push(format!("{}: a summon, x{summon_more:.3} (Warband, Warlord's Banner).", s.name));
        }
    }
    // Stormheart: every 5 fires a 6 s crackle, up to 6 arcs a second (as many as the enemies in reach), each 50 % of
    // a sigil hit per ring that carries it (2 rings: the whole hit). The hit is the mean single hit of the fires.
    let mut procs = Vec::new();
    let rings = copies(g(combat::STORMHEART_TAG)).min(2) as f64;
    let fires: f64 = sigils.iter().map(|s| s.fires_per_sec).sum();
    let hits: f64 = sigils.iter().map(|s| s.fires_per_sec * s.hits_on_targets).sum();
    if rings > 0.0 && hits > 0.0 {
        let mean_hit = sigils.iter().map(|s| s.dps).sum::<f64>() / hits;
        let mean_hit_boss = sigils.iter().map(|s| s.dps_boss).sum::<f64>() / hits;
        let uptime = (fires / combat::STORMHEART_FIRES * combat::STORMHEART_SECONDS).min(1.0);
        let arcs = combat::STORMHEART_ARCS.min(inp.targets.max(1.0)) * uptime;
        let share = combat::STORMHEART_SHARE * rings;
        let hit = mean_hit * share;
        notes.push(format!("Stormheart: crackling {:.0} % of the time, {arcs:.2} arcs/s of {:.0} % of a sigil hit.", uptime * 100.0, share * 100.0));
        procs.push(MinionDps { row: "Stormheart".into(), count: rings as i64, damage_scale: share, attacks_per_sec: arcs, hit, dps: arcs * hit, dps_boss: arcs * mean_hit_boss * share });
    }
    let minions: Vec<MinionDps> = inp
        .army
        .iter()
        .map(|m| {
            let hit = player_hit * m.damage_scale * minion_bonus;
            let dps = m.count as f64 * m.attacks_per_sec * hit;
            MinionDps { row: m.row.clone(), count: m.count, damage_scale: m.damage_scale, attacks_per_sec: m.attacks_per_sec, hit, dps, dps_boss: dps * boss }
        })
        .collect();
    let mut minions = minions;
    if let Some((b, tick)) = cross {
        let ticks = plan.bonus[b];
        let i = bonuses[b].action;
        let a = &mut attacks[i];
        let v = ticks * tick;
        a.dps += v;
        a.dps_boss += v * boss;
        if a.casts_per_sec > 0.0 {
            a.extra += v / a.casts_per_sec;
            a.extra_boss += v * boss / a.casts_per_sec;
        }
        notes.push(format!("Holy Cross: {ticks:.2} ticks/s of 30 % of {}'s hit (one cross at a time).", a.name));
    }
    for (s, stays) in summons.iter().zip(&plan.bonus) {
        let a = &attacks[s.attack];
        let standing = (stays * s.seconds).min(s.max);
        let dps = standing * s.attacks_per_sec * s.hit;
        notes.push(format!("{} ({}): {standing:.2} standing from {:.2} casts/s of {} ({} s each, {} at most).", s.row, s.node, a.casts_per_sec, a.name, s.seconds, s.max));
        minions.push(MinionDps { row: format!("{} ({})", s.row, s.node), count: standing.round() as i64, damage_scale: s.damage_scale, attacks_per_sec: s.attacks_per_sec, hit: s.hit, dps, dps_boss: dps * boss });
    }
    let total = attacks.iter().map(|a| a.dps).sum::<f64>() + basic.dps + sigils.iter().map(|s| s.dps).sum::<f64>() + minions.iter().chain(&procs).map(|m| m.dps).sum::<f64>();
    let total_boss = attacks.iter().map(|a| a.dps_boss).sum::<f64>() + basic.dps_boss + sigils.iter().map(|s| s.dps_boss).sum::<f64>() + minions.iter().chain(&procs).map(|m| m.dps_boss).sum::<f64>();
    let busy: f64 = attacks.iter().map(|a| a.casts_per_sec * a.cast_time).sum();
    Dps2 { attacks, basic, sigils, minions, procs, player_hit, attack_time_share: busy, basic_share: basic_rate * swing, total, total_boss }
}

/// Heavy Hand Pact (`SecondaryBuild.DoubleEnergyMoreDamage`, 0x4c4d770): the secondary attack's base damage
/// x1.4 per copy.
const HEAVY_HAND_TAG: &str = "EasyRPG.Items.Modifiers.SecondaryBuild.DoubleEnergyMoreDamage";
const HEAVY_HAND_MORE: f64 = 1.4;

pub(super) fn copies(x: f64) -> i32 {
    (x + 0.5).floor().max(0.0) as i32
}

// Sigil charge and fire rules of the game code (research/patch-27085696/CHARGE-27112094.md, RVAs of build 27136414).
/// Charge of a basic swing to each sigil (lambda 0x4c3f240).
const BASIC_CHARGE: f64 = 0.5;
/// Charge of an attack to its own line's sigil, x its AttackChargeScale (`DRBalanceSigils`, 1 when absent), or x
/// `ChargePerAttackSecond` x its seconds since 27444596 (`SigilBalance::attack_charge`).
const LINKED_CHARGE: f64 = 1.0;
/// Share of an attack's charge the other sigil gets, per Oath Mastery level (0x4c3ed50), capped at 1. Build
/// 27229859 reads it from `DRBalanceMastery.CrossChargePerMasteryLevel` (0.000625).
const CROSS_CHARGE_PER_MASTERY: f64 = 0.01;
/// `SigilFireCeiling*` is the most fires of one sigil per this window: a gate of 2 / Ceiling s between fires
/// (0x4e708c0). A gated fire keeps its charge and the next one deals x StoredBars, so in steady state the
/// ceiling is a rate limit and no damage is lost.
const FIRE_CEILING_WINDOW_SECONDS: f64 = 2.0;
/// Charges a fire needs (0x4c3f900; table at 0x87cae60, the same 26 values in 27181205): default 5. The x0.8 of
/// the RapidRite oathword and of the Wide Reach keystone (x0.8^n before 27181205, x0.8 at most since) are not
/// applied (neither is counted); the sigil tree kits are (`SigilKits`).
const CHARGES_NEEDED_DEFAULT: f64 = 5.0;
const CHARGES_NEEDED: [(&str, f64); 26] = [
    ("ArcaneApocalypse", 2.5),
    ("ArcaneOrb", 2.5),
    ("ArcaneTotem", 5.5),
    ("BloodDragons", 6.5),
    ("DeathBlades", 5.0),
    ("ArcaneSeed", 4.5),
    ("SpinnigBlade", 5.0),
    ("Toxicity", 4.0),
    ("BurningShield", 6.5),
    ("CarnageOfFire", 6.0),
    ("DelusionOfZelkors", 3.0),
    ("DragonFlame", 5.0),
    ("FieryTotem", 4.0),
    ("FireBeam", 4.0),
    ("FireAtom", 3.0),
    ("RainOfFlames", 3.0),
    ("ChainLightning", 3.5),
    ("ElectricDragons", 5.0),
    ("EyeOfTheStorm", 6.5),
    ("FerocityOfWolves", 4.0),
    ("LightningPlasma", 3.5),
    ("LightningTotem", 7.0),
    ("Spark", 5.0),
    ("StarBlades", 2.5),
    ("StaticCharge", 2.0),
    ("Vortex", 2.5),
];

fn charges_needed(sigil: &str) -> f64 {
    CHARGES_NEEDED.iter().find(|(id, _)| *id == sigil).map(|(_, n)| *n).unwrap_or(CHARGES_NEEDED_DEFAULT)
}

/// One thing the player can do repeatedly: seconds per use, energy per use, damage per use.
struct Action {
    time: f64,
    cost: f64,
    value: f64,
}

/// A sigil in the rotation: charge a fire needs, charge each action adds per use, damage of a fire each action
/// triggers, and its fire ceiling per second.
#[derive(Clone)]
struct SigilLine {
    needed: f64,
    charges: Vec<f64>,
    fire_value: Vec<f64>,
    ceiling: Option<f64>,
}

/// Something an action brings at most once per use, with a ceiling per second: a summoned minion's stay (Ossuary:
/// one brute per Echoed Torment cast, 4 at most for 10 s, so 0.4 stays a second). Value: damage of one.
struct Bonus {
    action: usize,
    per_use: f64,
    cap: f64,
    value: f64,
}

/// Uses per second of each action, per sigil the fires per second each action triggers, and the bonuses per second.
#[derive(Debug)]
struct Plan {
    rates: Vec<f64>,
    fires: Vec<Vec<f64>>,
    bonus: Vec<f64>,
}

/// The rotation that deals the most damage, as a linear programme. The last action is the basic swing.
/// A sigil fires on a charge event that finds its bar full, and the overflow is kept (0x4c459c0): so an action
/// can trigger a fire only if it charges the sigil, at most once per use, and in steady state the fires use up
/// the charge. Variables: the rate r of each action, and per sigil the fires F triggered by each action.
/// Constraints: time sum(r t) <= 1, energy sum(r c) <= regen, and per sigil: needed x sum(F) <= sum(r x charge),
/// F(a) <= r(a) when a charges it (0 otherwise), sum(F) <= ceiling. Damage: sum(r x value) + sum(F x fire value).
fn best_rotation(actions: &[Action], sigils: &[SigilLine], bonuses: &[Bonus], regen: f64) -> Plan {
    let n = actions.len();
    let first_bonus = n + n * sigils.len();
    let width = first_bonus + bonuses.len();
    let mut rows: Vec<(Vec<f64>, f64)> = vec![(actions.iter().map(|a| a.time).collect(), 1.0), (actions.iter().map(|a| a.cost).collect(), regen.max(0.0))];
    let mut c: Vec<f64> = actions.iter().map(|a| a.value).collect();
    for (k, s) in sigils.iter().enumerate() {
        let fire = |a: usize| n + n * k + a;
        let mut bar = vec![0.0; width];
        for a in 0..n {
            bar[a] = -s.charges[a];
            bar[fire(a)] = s.needed;
            let mut trigger = vec![0.0; width];
            trigger[fire(a)] = 1.0;
            if s.charges[a] > 0.0 {
                trigger[a] = -1.0;
            }
            rows.push((trigger, 0.0));
        }
        rows.push((bar, 0.0));
        if let Some(cap) = s.ceiling {
            let mut ceiling = vec![0.0; width];
            for a in 0..n {
                ceiling[fire(a)] = 1.0;
            }
            rows.push((ceiling, cap.max(0.0)));
        }
        c.extend(&s.fire_value);
    }
    // Bonus b: u <= per_use x r(action), u <= cap.
    for (b, bonus) in bonuses.iter().enumerate() {
        let mut per = vec![0.0; width];
        per[first_bonus + b] = 1.0;
        per[bonus.action] = -bonus.per_use;
        rows.push((per, 0.0));
        let mut cap = vec![0.0; width];
        cap[first_bonus + b] = 1.0;
        rows.push((cap, bonus.cap.max(0.0)));
        c.push(bonus.value);
    }
    for (r, _) in &mut rows {
        r.resize(width, 0.0);
    }
    let x = maximize(&c, &rows);
    Plan {
        rates: x[..n].to_vec(),
        fires: (0..sigils.len()).map(|k| x[n + n * k..n + n * (k + 1)].to_vec()).collect(),
        bonus: x[first_bonus..].to_vec(),
    }
}

/// Maximises c.x under rows (a, b): a.x <= b, x >= 0, every b >= 0 (so x = 0 is feasible): a dense tableau
/// simplex with Bland's rule, which cannot cycle. Returns x.
fn maximize(c: &[f64], rows: &[(Vec<f64>, f64)]) -> Vec<f64> {
    const EPS: f64 = 1e-9;
    let (n, m) = (c.len(), rows.len());
    let w = n + m + 1;
    // Rows 0..m: constraints with their slack; row m: reduced costs (-c), last column: values.
    let mut t: Vec<Vec<f64>> = rows
        .iter()
        .enumerate()
        .map(|(i, (a, b))| {
            let mut r = vec![0.0; w];
            r[..n].copy_from_slice(a);
            r[n + i] = 1.0;
            r[w - 1] = *b;
            r
        })
        .collect();
    let mut obj = vec![0.0; w];
    for (o, v) in obj.iter_mut().zip(c) {
        *o = -v;
    }
    t.push(obj);
    let mut basis: Vec<usize> = (n..n + m).collect();
    // Scale-aware tolerance: values run to the tens of thousands, times to tenths of a second.
    let tol = EPS * c.iter().fold(1.0f64, |a, v| a.max(v.abs()));
    while let Some(enter) = (0..w - 1).find(|&j| t[m][j] < -tol) {
        let leave = (0..m).filter(|&i| t[i][enter] > EPS).min_by(|&i, &k| {
            let (ri, rk) = (t[i][w - 1] / t[i][enter], t[k][w - 1] / t[k][enter]);
            ri.total_cmp(&rk).then(basis[i].cmp(&basis[k]))
        });
        // No row limits it: unbounded, which the time row rules out; stop with the current vertex.
        let Some(leave) = leave else {
            break;
        };
        let p = t[leave][enter];
        for v in &mut t[leave] {
            *v /= p;
        }
        let pivot = t[leave].clone();
        for (i, r) in t.iter_mut().enumerate() {
            let f = r[enter];
            if i != leave && f != 0.0 {
                for (v, pv) in r.iter_mut().zip(&pivot) {
                    *v -= f * pv;
                }
            }
        }
        basis[leave] = enter;
    }
    let mut x = vec![0.0; n];
    for (i, &bv) in basis.iter().enumerate() {
        if bv < n {
            x[bv] = t[i][w - 1].max(0.0);
        }
    }
    x
}

/// A minion an oath hook summons when an attack ends (`SummonMinion` on `AttackEnded`; Ossuary: a Skeleton Brute out
/// of each Echoed Torment pillar). One per cast of the attack x chance / every (one pillar a cast, inferred), each
/// standing the hook's `Seconds`, at most `MaxActive` at once; an attack every mean AttackInterval of its
/// DT_MinionInfo row. A blow is the player's hit x DamageScale like the army, except Ossuary's: 30 % of the primary
/// attack's hit. Both take the minion bonuses (Warband, Warlord's Banner).
struct Summon {
    attack: usize,
    row: String,
    node: String,
    per_cast: f64,
    seconds: f64,
    max: f64,
    attacks_per_sec: f64,
    hit: f64,
    damage_scale: f64,
}

fn summons(gd: &GameData2, inp: &DpsInput, attacks: &[AttackDps2], player_hit: f64, minion_bonus: f64) -> Vec<Summon> {
    let mut out = Vec::new();
    let Some(oath) = &inp.oath else { return out };
    for n in &oath.tree.nodes {
        if oath.rank(&n.id) <= 0 {
            continue;
        }
        let key = format!("{}.{}", oath.tree.id, n.id);
        for e in gd.hooks.get(&key).into_iter().flatten() {
            if e.verb != "SummonMinion" || e.trigger != "AttackEnded" {
                continue;
            }
            let Some(attack) = attacks.iter().position(|a| e.attack_rows.iter().any(|r| r.eq_ignore_ascii_case(&a.id))) else { continue };
            let Some(m) = gd.minions.iter().find(|m| m.row.eq_ignore_ascii_case(&e.minion_row)) else { continue };
            let mean = (m.interval.0 + m.interval.1) / 2.0;
            let hit = if key == combat::OSSUARY_HOOK {
                attacks.iter().find(|x| x.slot.eq_ignore_ascii_case("primary")).map_or(0.0, |p| p.hit) * combat::OSSUARY_PRIMARY_SHARE
            } else {
                player_hit * m.damage_scale * e.damage_scale.max(0.0)
            } * minion_bonus;
            out.push(Summon {
                attack,
                row: m.row.clone(),
                node: n.id.clone(),
                per_cast: e.chance.clamp(0.0, 1.0) / e.every as f64,
                seconds: e.seconds,
                max: if e.max_active > 0 { e.max_active as f64 } else { f64::INFINITY },
                attacks_per_sec: if mean > 0.0 { 1.0 / mean } else { 0.0 },
                hit,
                damage_scale: m.damage_scale,
            });
        }
    }
    out
}

/// Damage per cast of `attack` from the oath's hooks (DT_SubClassHooks_*) that spawn attacks: a fixed multiplier
/// of the player's hit, or a damage scale of the attack's hit, x chance / every.
fn hook_damage(gd: &GameData2, oath: &OathView, attack: &str, player_hit: f64, attack_hit: f64) -> f64 {
    let mut out = 0.0;
    for n in &oath.tree.nodes {
        let r = oath.rank(&n.id);
        if r <= 0 {
            continue;
        }
        for e in gd.hooks.get(&format!("{}.{}", oath.tree.id, n.id)).into_iter().flatten() {
            if [combat::DARK_ORBIT_HOOK, combat::HOLY_CROSS_HOOK].contains(&format!("{}.{}", oath.tree.id, n.id).as_str()) {
                continue;
            }
            if e.verb != "SpawnAttack" || !matches!(e.trigger.as_str(), "CastStarted" | "CastStrike" | "CastHit") || !e.attack_rows.iter().any(|a| a == attack) {
                continue;
            }
            // 13 December patch: "Eleven oath nodes now deal the share of an attack their text names ... Before, they
            // dealt that share of your bare damage": the fixed multiplier now applies to the attack's hit.
            let _ = player_hit;
            let per = if e.fixed_multiplier > 0.0 { e.fixed_multiplier * attack_hit } else { e.damage_scale * attack_hit };
            out += per * e.chance.clamp(0.0, 1.0) / e.every as f64;
        }
    }
    out
}

/// A sigil fire's damage before the trigger's term: `hit(m)` is the average hit of a fire whose triggering hit
/// has `SigilDamageMultiplier` m, and `boss` the factor on elites and bosses.
struct SigilUnit {
    /// First bracket of Skill without the trigger term, and everything that multiplies it.
    first: f64,
    per_first: f64,
    boss: f64,
}

impl SigilUnit {
    /// CHARGE-27112094 Q1 (0x4c49a30, confirmed): the trigger adds (m - 1) inside Skill's first bracket. m is the
    /// attack row's DamageMultiplier for a weapon attack, 1 for a basic swing (its bonus and the s30 term, not
    /// traced, are taken as 0).
    fn hit(&self, m: f64) -> f64 {
        (self.first + m - 1.0).max(0.0) * self.per_first
    }
}

/// One sigil hit (FORMULES 8, CHARGE-27112094 Q1): the player's hit without Attack% / Scholar's Insight /
/// Endless.Attack, of the sigil's element, x Skill x 2 x SigilBaseScale, with the sigil crit chance and
/// multiplier. The returned view holds the hit of a fire on a basic swing.
fn sigil_hit(st: &Stats2, sigil: &SigilRow, slot: &str, cards: &CardEffects, element_more: f64, base_scale: f64) -> (SigilDps, SigilUnit) {
    let (gr, d) = (&st.groups, &st.derived);
    let g = |t: &str| st.attributes.get(t).copied().unwrap_or(0.0);
    let endless = gr.endless - gr.endless_attack + gr.endless_sigil;
    let choice = gr.choice - gr.attack_pct - gr.scholar;
    let elem = match sigil.element.as_str() {
        "Fire" => gr.fire,
        "Lightning" => gr.lightning,
        "Arcane" => gr.arcane,
        _ => 0.0,
    };
    // Forged SigilDamage: "both sigils' hits x (1 + it)" (tag comment; its place in the sigil hit is inferred).
    let base = gr.flat * gr.more_sigil * (1.0 + choice) * (1.0 + elem) * (1.0 + endless) * cards.more * element_more * (1.0 + gr.forged_sigil);
    let slot_mult = g(&format!("EasyRPG.Attributes.Abilities.{slot}Sigil.DamageMultiplier"));
    // The sigil's own multiplier: its table value plus item and tree lines on the same tag.
    let own = sigil.damage_mult + g(&sigil.damage_tag) + g(&sigil.bonus_tag);
    let family: f64 = sigil.families.iter().map(|f| g(&format!("EasyRPG.OffhandCategories.{f}.Damage%Bonus"))).sum();
    let first = slot_mult + own + family + A::SIGIL_S28;
    let second = 1.0 + d.sigil_damage + (d.sigil_charge_speed - 1.0).max(0.0) + gr.scholar;
    let crit_mult = (2.25 + gr.sigil_crit_damage) * (1.0 + endless + gr.endless_sigil_crit) / (1.0 + endless);
    let p = d.sigil_crit_chance;
    let crit = 1.0 + p * (crit_mult * cards.crit_more - 1.0);
    let boss = (1.0 + gr.boss) * (1.0 + endless + gr.endless_boss) / (1.0 + endless) * (1.0 + gr.forged_boss) * cards.boss_more;
    let unit = SigilUnit { first, per_first: base * second * 2.0 * base_scale * crit, boss };
    let hit = unit.hit(1.0);
    let view = SigilDps {
        id: sigil.id.clone(),
        name: sigil.name.clone(),
        slot: slot.to_lowercase(),
        element: sigil.element.clone(),
        skill_mult: first * second,
        crit_chance: p,
        crit_mult,
        base_scale,
        hit,
        hit_boss: hit * unit.boss,
        ..Default::default()
    };
    (view, unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2::data::NodeEffectRow;

    #[test]
    fn free_nodes_count_without_a_rank_and_sigil_insight_buys_no_tag() {
        // Build 27181205: the free `q` node carries +10 % max health; `qmod` lost its ChosenModifier effect.
        let effect = |tag: &str| NodeEffectRow { target: "Tag".into(), tag: tag.into(), per_rank: 0.1 };
        let q = OathNodeRow { id: "q".into(), kind: "Attack".into(), free: true, effects: vec![effect("MaxHealth%")], ..Default::default() };
        let qmod = OathNodeRow { id: "qmod".into(), kind: "SigilInsight".into(), ranks: 3, ..Default::default() };
        let tree = OathRow { nodes: vec![q, qmod], ..Default::default() };
        let gd = GameData2::for_tests();
        let none = OathState::default();
        assert_eq!(OathView { tree: &tree, state: &none }.tags(&gd), vec![("MaxHealth%".to_string(), 0.1)]);
        // A stale choice on the Sigil Insight node and an explicit rank on q change nothing.
        let st = OathState { ranks: [("q".to_string(), 1), ("qmod".to_string(), 3)].into(), choices: [("qmod".to_string(), "Some.Modifier".to_string())].into(), ..Default::default() };
        assert_eq!(OathView { tree: &tree, state: &st }.tags(&gd), vec![("MaxHealth%".to_string(), 0.1)]);
    }

    #[test]
    fn sigil_tree_kits_change_charge_and_fire() {
        assert_eq!(SigilKits::default().needed(), 1.0);
        assert!((SigilKits { quick_fire: 1, stored_fire: 0 }.needed() - 0.94).abs() < 1e-12);
        // 0.06 + 0.03 x 3 = 0.15, capped at 0.12.
        assert!((SigilKits { quick_fire: 4, stored_fire: 0 }.needed() - 0.88).abs() < 1e-12);
        let stored = SigilKits { quick_fire: 0, stored_fire: 3 };
        assert_eq!(stored.needed(), 2.0);
        assert!((stored.fire() - 2.0 * 1.16).abs() < 1e-12);
    }

    fn time_share(actions: &[Action], rates: &[f64]) -> f64 {
        actions.iter().zip(rates).map(|(a, r)| a.time * r).sum()
    }

    fn attack_and_swing(value: f64) -> [Action; 2] {
        [Action { time: 0.885, cost: 8.0, value }, Action { time: 0.31, cost: 0.0, value: 1209.0 }]
    }

    fn value(actions: &[Action], sigils: &[SigilLine], p: &Plan) -> f64 {
        let own: f64 = actions.iter().zip(&p.rates).map(|(a, r)| a.value * r).sum();
        own + sigils.iter().zip(&p.fires).map(|(s, f)| s.fire_value.iter().zip(f).map(|(v, f)| v * f).sum::<f64>()).sum::<f64>()
    }

    #[test]
    fn cheap_strong_attack_fills_the_time() {
        // 4443 per 0.885 s for 8 energy beats 1209 per 0.31 s; 30 energy/s pays for casting it all the time.
        let actions = attack_and_swing(4443.0);
        let p = best_rotation(&actions, &[], &[], 30.0);
        assert!((p.rates[0] - 1.0 / 0.885).abs() < 1e-9 && p.rates[1].abs() < 1e-12, "{p:?}");
    }

    #[test]
    fn energy_caps_the_attack_and_swings_fill_the_rest() {
        let actions = attack_and_swing(4443.0);
        let p = best_rotation(&actions, &[], &[], 2.0);
        assert!((p.rates[0] - 0.25).abs() < 1e-9, "{p:?}");
        assert!((time_share(&actions, &p.rates) - 1.0).abs() < 1e-9 && p.rates[1] > 0.0, "{p:?}");
    }

    #[test]
    fn basic_swings_alone_fire_the_sigil_as_their_charge_allows() {
        let actions = [Action { time: 0.31, cost: 0.0, value: 1209.0 }];
        let sigil = SigilLine { needed: 6.0, charges: vec![BASIC_CHARGE], fire_value: vec![20_000.0], ceiling: None };
        let p = best_rotation(&actions, &[sigil], &[], 0.0);
        assert!((p.rates[0] - 1.0 / 0.31).abs() < 1e-9, "{p:?}");
        assert!((p.fires[0][0] - p.rates[0] * BASIC_CHARGE / 6.0).abs() < 1e-9, "{p:?}");
    }

    #[test]
    fn the_linked_attack_fires_with_its_damage_multiplier() {
        // Swings bring charge cheaply; the attack's fires carry its (multiplier - 1) inside Skill.
        let actions = attack_and_swing(4443.0);
        let sigils = [SigilLine { needed: 6.0, charges: vec![1.0, 0.5], fire_value: vec![60_000.0, 20_000.0], ceiling: None }];
        let p = best_rotation(&actions, &sigils, &[], 30.0);
        assert!(p.fires[0][0] > 0.0 && p.rates[1] > 0.0, "{p:?}");
        // A fire needs the charge and a charging cast to trigger it.
        let charged = p.rates[0] * 1.0 + p.rates[1] * 0.5;
        assert!(6.0 * (p.fires[0][0] + p.fires[0][1]) <= charged + 1e-9 && p.fires[0][0] <= p.rates[0] + 1e-9, "{p:?}");
        let swing_line = [SigilLine { charges: vec![0.5], fire_value: vec![20_000.0], ..sigils[0].clone() }];
        let swings_only = best_rotation(&actions[1..], &swing_line, &[], 30.0);
        assert!(value(&actions, &sigils, &p) > value(&actions[1..], &swing_line, &swings_only), "{p:?}");
    }

    #[test]
    fn an_action_that_does_not_charge_cannot_fire() {
        let actions = attack_and_swing(4443.0);
        let sigils = [SigilLine { needed: 5.0, charges: vec![0.0, 0.5], fire_value: vec![1e9, 20_000.0], ceiling: None }];
        let p = best_rotation(&actions, &sigils, &[], 30.0);
        assert!(p.fires[0][0] == 0.0, "{p:?}");
    }

    #[test]
    fn the_fire_ceiling_caps_the_fires() {
        let actions = [Action { time: 0.1, cost: 0.0, value: 1.0 }];
        let p = best_rotation(&actions, &[SigilLine { needed: 2.0, charges: vec![1.0], fire_value: vec![50_000.0], ceiling: Some(4.0 / FIRE_CEILING_WINDOW_SECONDS) }], &[], 0.0);
        assert!((p.fires[0][0] - 2.0).abs() < 1e-9, "{p:?}");
    }

    #[test]
    fn charges_needed_come_from_the_code_table() {
        assert_eq!((charges_needed("CarnageOfFire"), charges_needed("StaticCharge"), charges_needed("Unknown")), (6.0, 2.0, CHARGES_NEEDED_DEFAULT));
    }

    #[test]
    fn summon_stays_are_capped() {
        // Two attacks of 1 s; B summons a minion worth 1000 a stay, 0.4 stays a second at most (4 for 10 s).
        let actions = [Action { time: 1.0, cost: 0.0, value: 300.0 }, Action { time: 1.0, cost: 0.0, value: 100.0 }];
        let bonus = [Bonus { action: 1, per_use: 1.0, cap: 0.4, value: 1000.0 }];
        let p = best_rotation(&actions, &[], &bonus, 30.0);
        // B only up to the cap, A for the rest of the time.
        assert!((p.rates[1] - 0.4).abs() < 1e-6 && (p.rates[0] - 0.6).abs() < 1e-6, "{p:?}");
        assert!((p.bonus[0] - 0.4).abs() < 1e-6);
    }
}
