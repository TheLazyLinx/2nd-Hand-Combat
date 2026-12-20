//! The exchange of fire in one 1914 battle, measured from the opt-in shot log
//! (`Battle::record_shots`) and read-only contact queries.
//!
//! Separates rifles from heavy MGs, direct from area fire, hits on the intended man from hits on
//! another enemy, friendly hits and hits on men already down, and hits from the casualties they
//! cause. Counts every round, misses included, by range to the aim point. Measures
//! identification apart from shooting: how many able men hold a fresh sighting of an enemy, and
//! how long a soldier fired on directly takes to see the man firing at him.
//!
//! Invariant: the collector only reads. It takes the shot log and queries contacts and compact
//! unit records, so a battle plays out exactly as it does unmeasured (`shot_log` tests in
//! sim-core); the step timings it would add are why `report1914` does not run it.

use crate::report1914_variants::Variant;
use sim_core::*;
use std::collections::{BTreeMap, BTreeSet};

/// Contacts are polled every this many ticks: the far-sighting sample interval (0.5 s).
const POLL_TICKS: u32 = 10;
const TICK_SECONDS: f64 = 0.05;
/// A Seen contact no older than this counts as a fresh identification at a poll.
const FRESH_SECONDS: f64 = POLL_TICKS as f64 * TICK_SECONDS + 1e-6;
/// Upper bounds (m) of the range bands; the last band is open.
pub const RANGE_BANDS: [f64; 6] = [50.0, 100.0, 150.0, 200.0, 300.0, 400.0];

/// How one class of fire (side, weapon, aim) did.
#[derive(Default, Clone, Copy)]
pub struct FireTally {
    pub shots: u32,
    /// Struck the man aimed at.
    pub intended_hits: u32,
    /// Struck a different enemy, or any enemy with area fire.
    pub other_enemy_hits: u32,
    pub friendly_hits: u32,
    /// Struck a man already down before this tick.
    pub hits_on_downed: u32,
    /// Enemies put down by this fire (each man once, by the first round that struck him that tick).
    pub casualties: u32,
    pub friendly_casualties: u32,
}

/// Shots and enemy hits in one range band.
#[derive(Default, Clone, Copy)]
pub struct BandTally {
    pub shots: u32,
    pub enemy_hits: u32,
    pub intended_hits: u32,
}

/// Soldiers of one side fired on directly, and whether they saw who was firing.
#[derive(Default, Clone)]
pub struct IdentTally {
    /// Distinct (soldier, enemy firing directly at him) pairs.
    pub pairs: u32,
    /// The soldier already held a fresh sighting of that enemy when first fired on.
    pub already_identified: u32,
    /// Seconds from the first round at him to his first fresh sighting of the firer.
    pub delays: Vec<f64>,
    /// Never saw the firer before going down or the battle's end.
    pub never_identified: u32,
}

/// Class of fire: firing side, weapon id, fired from a mount, aim.
pub type FireKey = (u32, &'static str, bool, ShotAim);

#[derive(Default, Clone)]
pub struct FireStats {
    pub factions: Vec<FactionResult>,
    /// Direct placement groups, without double counting parent groups.
    pub groups: BTreeMap<(u32, Option<u32>), GroupOutcome>,
    pub reason: String,
    pub winner: Option<u32>,
    pub elapsed: f64,
    pub by_fire: BTreeMap<FireKey, FireTally>,
    /// Per (side, mounted, band index).
    pub by_range: BTreeMap<(u32, bool, usize), BandTally>,
    /// Per side: men who fired at least one round.
    pub shooters: BTreeMap<u32, u32>,
    /// Per side: fire on its soldiers.
    pub ident: BTreeMap<u32, IdentTally>,
    /// Per side: (able soldier-polls with a fresh sighting, able soldier-polls).
    pub eyes: BTreeMap<u32, (u64, u64)>,
    /// Per side: distinct (observer, enemy) pairs ever freshly sighted.
    pub pairs_sighted: BTreeMap<u32, u32>,
    /// The attackers' (side 0) support: seconds to the last round from their emplaced guns, and
    /// to the first man of theirs charging, with (crew down, crew) of those guns at that moment.
    pub support: ChargeSupport,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct GroupOutcome {
    pub name: String,
    pub kia: u32,
    pub wia: u32,
    pub fled: u32,
    pub surrendered: u32,
    pub broken: u32,
    pub effective: u32,
    pub pinned: u32, // subset of effective
    pub last_down_tick: u32,
    pub before_last_down: Vec<Behavior>,
}

/// When French support last fired and when the first Frenchman charged.
#[derive(Default, Clone, Copy)]
pub struct ChargeSupport {
    pub gun_crew: u32,
    pub last_gun_round_s: Option<f64>,
    pub first_charge_s: Option<f64>,
    pub crew_down_at_charge: u32,
}

pub fn band(range: f64) -> usize {
    RANGE_BANDS
        .iter()
        .position(|&b| range < b)
        .unwrap_or(RANGE_BANDS.len())
}

fn read_u32(rec: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(rec[at..at + 4].try_into().unwrap())
}

/// Per unit id: (side, down, fled). Down means no hit points left or incapacitated.
pub(crate) fn unit_states(
    battle: &Battle,
    buf: &mut Vec<u8>,
    codes: (u8, u8),
) -> BTreeMap<u32, (u32, bool, bool)> {
    battle.write_compact_units(buf);
    buf.as_chunks::<COMPACT_UNIT_BYTES>()
        .0
        .iter()
        .map(|rec| {
            let hp = f64::from_le_bytes(
                rec[COMPACT_OFFSET_HP..COMPACT_OFFSET_HP + 8]
                    .try_into()
                    .unwrap(),
            );
            let behavior = rec[COMPACT_OFFSET_BEHAVIOR];
            let down = hp <= 0.0 || behavior == codes.0;
            (
                read_u32(rec, COMPACT_OFFSET_ID),
                (
                    read_u32(rec, COMPACT_OFFSET_FACTION),
                    down,
                    behavior == codes.1,
                ),
            )
        })
        .collect()
}

pub fn run_fire(mut scenario: Scenario, seed: u32, variant: &Variant) -> FireStats {
    scenario.seed = seed;
    (variant.apply)(&mut scenario);
    let groups: BTreeMap<_, _> = scenario.units.iter().map(|u| (u.id, u.group)).collect();
    let names: BTreeMap<_, _> = scenario
        .groups
        .iter()
        .map(|g| (g.id, g.name.clone()))
        .collect();
    let mut previous = Vec::new();
    let mut battle = Battle::new(scenario).expect("preset starts");
    battle.record_shots(true);
    let codes = (
        encode_behavior(&Behavior::Incapacitated),
        encode_behavior(&Behavior::Fled),
    );
    let mut buf = Vec::new();
    let mut states = unit_states(&battle, &mut buf, codes);
    let mut stats = FireStats::default();
    let mut shooters: BTreeSet<u32> = BTreeSet::new();
    // (victim, firer) -> tick of the first direct round at him, still unidentified.
    let mut pending: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut fired_on: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut fresh: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut sighted: BTreeSet<(u32, u32)> = BTreeSet::new();
    // Guns are crewed on the first step.
    let mut crew: Option<BTreeSet<u32>> = None;
    let charging = encode_behavior(&Behavior::Charging);
    while battle.result().is_none() {
        battle.step();
        let tick = battle.tick();
        let crew = crew.get_or_insert_with(|| {
            let ids: BTreeSet<u32> = battle
                .snapshot()
                .emplaced_weapons
                .iter()
                .filter(|w| w.faction == Some(0))
                .flat_map(|w| {
                    w.crew_ids
                        .iter()
                        .copied()
                        .chain(w.gunner_id)
                        .chain(w.loader_id)
                })
                .collect();
            stats.support.gun_crew = ids.len() as u32;
            ids
        });
        std::mem::swap(&mut previous, &mut buf);
        let after = unit_states(&battle, &mut buf, codes);
        // Capture every simultaneous loss, including melee. A later bleed-out is not a new loss.
        for rec in previous.as_chunks::<COMPACT_UNIT_BYTES>().0 {
            let id = read_u32(rec, COMPACT_OFFSET_ID);
            if !states[&id].1 && after[&id].1 {
                let group = stats.groups.entry((after[&id].0, groups[&id])).or_default();
                if group.last_down_tick != tick {
                    group.last_down_tick = tick;
                    group.before_last_down.clear();
                }
                group
                    .before_last_down
                    .push(BEHAVIOR_CODES[rec[COMPACT_OFFSET_BEHAVIOR] as usize].clone());
            }
        }
        let mut downed_this_tick: BTreeSet<u32> = BTreeSet::new();
        for r in battle.take_shot_records() {
            let side = states.get(&r.shooter_id).map_or(0, |s| s.0);
            shooters.insert(r.shooter_id);
            let range = (r.aim_point.x - r.origin.x).hypot(r.aim_point.y - r.origin.y);
            let tally = stats
                .by_fire
                .entry((side, r.weapon_id, r.mounted, r.aim))
                .or_default();
            let b = stats
                .by_range
                .entry((side, r.mounted, band(range)))
                .or_default();
            tally.shots += 1;
            b.shots += 1;
            if side == 0 && r.mounted {
                stats.support.last_gun_round_s = Some(f64::from(tick) * TICK_SECONDS);
            }
            if let Some(victim) = r.hit_unit_id {
                let was_down = states.get(&victim).is_some_and(|s| s.1);
                let now_down = after.get(&victim).is_some_and(|s| s.1);
                if r.friendly_fire {
                    tally.friendly_hits += 1;
                } else if was_down {
                    tally.hits_on_downed += 1;
                } else {
                    b.enemy_hits += 1;
                    if r.intended_target_id == Some(victim) {
                        tally.intended_hits += 1;
                        b.intended_hits += 1;
                    } else {
                        tally.other_enemy_hits += 1;
                    }
                }
                if !was_down && now_down && downed_this_tick.insert(victim) {
                    if r.friendly_fire {
                        tally.friendly_casualties += 1;
                    } else {
                        tally.casualties += 1;
                    }
                }
            }
            if let Some(target) = r.intended_target_id {
                if fired_on.insert((target, r.shooter_id)) {
                    let target_side = states.get(&target).map_or(0, |s| s.0);
                    let id = stats.ident.entry(target_side).or_default();
                    id.pairs += 1;
                    if fresh.contains(&(target, r.shooter_id)) {
                        id.already_identified += 1;
                    } else {
                        pending.insert((target, r.shooter_id), r.tick);
                    }
                }
            }
        }
        // A soldier who went down before seeing his firer never identified him.
        pending.retain(|&(victim, _), _| {
            let down = after.get(&victim).is_some_and(|s| s.1);
            if down {
                let side = after[&victim].0;
                stats.ident.entry(side).or_default().never_identified += 1;
            }
            !down
        });
        if stats.support.first_charge_s.is_none() {
            let charge = buf.as_chunks::<COMPACT_UNIT_BYTES>().0.iter().any(|rec| {
                rec[COMPACT_OFFSET_BEHAVIOR] == charging
                    && read_u32(rec, COMPACT_OFFSET_FACTION) == 0
            });
            if charge {
                stats.support.first_charge_s = Some(f64::from(tick) * TICK_SECONDS);
                stats.support.crew_down_at_charge = crew
                    .iter()
                    .filter(|id| after.get(id).is_some_and(|s| s.1))
                    .count() as u32;
            }
        }
        states = after;
        if tick.is_multiple_of(POLL_TICKS) {
            fresh.clear();
            let frame = battle.viewer_frame(&Viewer::AllSeeing);
            for (&id, &(side, down, fled)) in &states {
                if down || fled {
                    continue;
                }
                let eyes = stats.eyes.entry(side).or_default();
                eyes.1 += 1;
                let Some(inspection) = frame.unit_inspection(id) else {
                    continue;
                };
                let mut any = false;
                for c in &inspection.contacts {
                    if c.source == ContactSource::Seen && c.age_seconds <= FRESH_SECONDS {
                        any = true;
                        fresh.insert((id, c.enemy_id));
                        if sighted.insert((id, c.enemy_id)) {
                            *stats.pairs_sighted.entry(side).or_default() += 1;
                        }
                    }
                }
                eyes.0 += u64::from(any);
            }
            pending.retain(|&(victim, firer), &mut first| {
                if !fresh.contains(&(victim, firer)) {
                    return true;
                }
                let side = states[&victim].0;
                let delay = f64::from(tick - first) * TICK_SECONDS;
                stats.ident.entry(side).or_default().delays.push(delay);
                false
            });
        }
    }
    for &(victim, _) in pending.keys() {
        let side = states.get(&victim).map_or(0, |s| s.0);
        stats.ident.entry(side).or_default().never_identified += 1;
    }
    for id in shooters {
        let side = states.get(&id).map_or(0, |s| s.0);
        *stats.shooters.entry(side).or_default() += 1;
    }
    let result = battle.result().unwrap();
    stats.factions.clone_from(&result.factions);
    for u in battle.snapshot().units {
        let id = groups[&u.id];
        let group = stats.groups.entry((u.faction, id)).or_default();
        if group.name.is_empty() {
            group.name = id.map_or_else(|| "Ungrouped".into(), |g| names[&g].clone());
        }
        match u.behavior {
            Behavior::Dead => group.kia += 1,
            Behavior::Incapacitated => group.wia += 1,
            Behavior::Fled => group.fled += 1,
            Behavior::Surrendered => group.surrendered += 1,
            _ => match u.morale.map(|m| m.state) {
                Some(MoraleStateKind::Broken) => group.broken += 1,
                state => {
                    group.effective += 1;
                    group.pinned += u32::from(state == Some(MoraleStateKind::Pinned));
                }
            },
        }
    }
    stats.reason = format!("{:?}", result.reason);
    stats.winner = result.winner;
    stats.elapsed = result.elapsed;
    stats
}
