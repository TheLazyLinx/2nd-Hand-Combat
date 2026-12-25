//! Fire that achieves nothing, for the conduct report (`conduct1914`): rounds that stop just in
//! front of the man who fired them, long runs of blind fire, and fighting that costs nobody.
//!
//! Invariant: defines all three itself, like the rest of the report, so that a wrong rule in the
//! simulation shows up here.

use crate::conduct1914::{within, Conduct, Fault, TICK_SECONDS};
use sim_core::*;
use std::collections::BTreeMap;

/// A round stops short when it strikes ground or a wall within this distance of its firer, on the
/// near half of its way.
pub const SHORT_ROUND_M: f64 = 40.0;
/// A man who fires this many blind rounds in a row is worth looking at.
pub const BLIND_ROUNDS_NOTED: u32 = 10;
/// Fighting goes on for this long after a shot.
pub const LULL_SECONDS: f64 = 30.0;

/// Counts rounds from hand weapons.
#[derive(Default)]
pub struct RoundsCollector {
    /// Each man's rounds at suspected spots since his last aimed shot.
    blind: BTreeMap<u32, u32>,
}

impl RoundsCollector {
    /// Counts one tick's `shots` for the sides of the men in `men` (in ID order).
    pub fn count(
        &mut self,
        sides: &mut BTreeMap<u32, Conduct>,
        men: &[ConductRecord],
        shots: &[ShotRecord],
    ) {
        for shot in shots.iter().filter(|s| !s.mounted) {
            let Ok(man) = men.binary_search_by_key(&shot.shooter_id, |m| m.unit_id) else {
                continue;
            };
            let side = sides.entry(men[man].faction).or_default();
            let short = u32::from(stopped_short(shot));
            if shot.aim == ShotAim::Direct {
                side.rounds.aimed += 1;
                side.rounds.aimed_short += short;
                self.blind.remove(&shot.shooter_id);
            } else {
                side.rounds.area += 1;
                side.rounds.area_short += short;
            }
            if short > 0 {
                side.note(
                    Fault::RoundStoppedShort,
                    shot.tick,
                    shot.shooter_id,
                    shot.origin,
                );
            }
            if shot.aim == ShotAim::SuspectedArea {
                let run = self.blind.entry(shot.shooter_id).or_default();
                *run += 1;
                side.rounds.most_blind = side.rounds.most_blind.max(*run);
                if *run == BLIND_ROUNDS_NOTED {
                    side.note(Fault::BlindRounds, shot.tick, shot.shooter_id, shot.origin);
                }
            }
        }
    }
}

fn stopped_short(shot: &ShotRecord) -> bool {
    let metres = |to: Point| (to.x - shot.origin.x).hypot(to.y - shot.origin.y);
    let flown = metres(shot.impact);
    shot.hit_unit_id.is_none()
        && matches!(shot.impact_kind, ImpactKind::Ground | ImpactKind::Obstacle)
        && flown < SHORT_ROUND_M
        && flown < 0.5 * metres(shot.aim_point)
}

/// Finds the longest fighting in which neither side lost a man, dead, down, captured or broken.
#[derive(Default)]
pub struct StandOff {
    last_shot: Option<u32>,
    sound: usize,
    ticks: u32,
    longest: u32,
}

impl StandOff {
    /// Counts tick `tick`, on which somebody `fired` or not and which left `sound` men.
    pub fn count(&mut self, tick: u32, fired: bool, sound: usize) {
        if fired {
            self.last_shot = Some(tick);
        }
        if sound < self.sound {
            self.ticks = 0;
        }
        self.sound = sound;
        if self
            .last_shot
            .is_some_and(|last| within(last, tick, LULL_SECONDS))
        {
            self.ticks += 1;
            self.longest = self.longest.max(self.ticks);
        }
    }

    pub fn longest_seconds(&self) -> f64 {
        f64::from(self.longest) * TICK_SECONDS
    }
}

#[cfg(test)]
#[path = "conduct1914_rounds_tests.rs"]
mod tests;
