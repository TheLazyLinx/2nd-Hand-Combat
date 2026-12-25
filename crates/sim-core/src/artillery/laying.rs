//! Where an off-map battery lays its next round, and how its men correct it (ADR 0034).
//!
//! Invariant: reads only what the battery's own men saw or were told, and bursts they can see;
//! never the position of an enemy nobody has seen.
use crate::{
    definitions::STEP,
    dispersion::next_uniform,
    map::visible_t,
    recognition::RANGE_ERROR_MAX,
    terrain::Terrain,
    types::*,
    unit::{ThreatMemory, Unit},
};
use std::collections::BTreeMap;

/// How near its target a battery's side must have spotted an enemy for it to fire (provisional):
/// about as far as shrapnel frightens.
const NEAR_TARGET_M: f64 = 40.0;
/// How long the battery goes by a sighting (provisional).
const SIGHTING_SECONDS: f64 = 10.0;
/// How high the smoke of a burst stands, for whether a man can see it (provisional).
const SMOKE_M: f64 = 3.0;
/// How much longer or shorter the next round goes after one that burst out of sight (provisional).
const LOST_ROUND_STEP_M: f64 = 20.0;

/// The last round a battery corrects from: the last its own men saw burst, or while they have seen
/// none, the last one.
#[derive(Clone, Debug)]
pub(crate) struct Fall {
    /// Where it was laid.
    aim: Point,
    burst: Point,
    /// Whether a man who had an enemy in view also saw it burst.
    seen: bool,
    /// By what share they misjudge the gap between the burst and an enemy.
    error: f64,
}

impl Fall {
    /// The aim that would have put this round on an enemy seen at `enemy`, as the men who saw it
    /// burst judge the gap.
    fn shifted_to(&self, enemy: Point) -> Point {
        let share = 1. + self.error;
        Point {
            x: self.aim.x + (enemy.x - self.burst.x) * share,
            y: self.aim.y + (enemy.y - self.burst.y) * share,
        }
    }

    /// A step beyond this round's range, or short of it if it went over, on the line from a man at
    /// `eye` to an enemy seen at `enemy`.
    fn step_from(&self, eye: Point, enemy: Point, step: f64) -> Point {
        let range = eye.distance(enemy);
        let step = if eye.distance(self.burst) < range {
            step
        } else {
            -step
        };
        let share = (eye.distance(self.aim) + step).max(0.) / range.max(1.);
        Point {
            x: eye.x + (enemy.x - eye.x) * share,
            y: eye.y + (enemy.y - eye.y) * share,
        }
    }
}

fn own_men<'a>(a: &'a Battery, units: &'a [Unit]) -> impl Iterator<Item = &'a Unit> {
    units
        .iter()
        .filter(|u| u.placement.faction == a.faction && u.can_act())
}

/// Whether the battery still goes by this contact.
fn lately(a: &Battery, t: &ThreatMemory, tick: u32) -> bool {
    is_hostile(a.faction, t.faction)
        && f64::from(tick.saturating_sub(t.tick)) * STEP <= SIGHTING_SECONDS
}

/// The enemies `u` has lately seen himself.
fn sightings<'a>(a: &'a Battery, u: &'a Unit, tick: u32) -> impl Iterator<Item = &'a ThreatMemory> {
    let contacts = u.perception.threats_slice().iter();
    contacts.filter(move |t| t.source == ContactSource::Seen && lately(a, t, tick))
}

/// Whether the battery must spare `at` because its own men are near.
fn spares(a: &Battery, units: &[Unit], at: Point) -> bool {
    a.lift_for_friendlies
        && units.iter().any(|u| {
            u.placement.faction == a.faction && u.can_act() && u.nav.position.distance(at) < 18.
        })
}

/// Where the battery would lay its next round now: the target an officer asked for, otherwise the
/// enemy nearest its target whom its own men have lately seen there. `None` when there is nobody
/// to shoot at or its own men are too near.
///
/// An enemy is taken to be where the men judge him to be. Once they have seen a round burst, they
/// tell how far it fell from each enemy they see, and the last aim shifts by that much. While
/// every round has burst out of sight, as in the dead ground before a ridge, a man who sees an
/// enemy can tell only whether the last was short or over, and calls a range a step longer or
/// shorter on his line to him, or the same again if a step would leave the battery's area. A
/// corrected aim goes before an uncorrected one.
pub(super) fn aim_point(a: &Battery, units: &[Unit], tick: u32) -> Option<Point> {
    if a.requested {
        return (!spares(a, units, a.target)).then_some(a.target);
    }
    let nearest = |aims: &mut dyn Iterator<Item = (u32, Point)>| {
        aims.map(|(id, at)| (at.distance(a.target), id, at))
            .filter(|&(d, _, at)| d <= NEAR_TARGET_M && !spares(a, units, at))
            .min_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)))
            .map(|(_, _, at)| at)
    };
    // By enemy ID: the newest of their own sightings, and where that man stands.
    let mut seen = BTreeMap::<u32, (u32, Point, Point)>::new();
    if let Some(f) = &a.fall {
        for u in own_men(a, units) {
            for t in sightings(a, u, tick) {
                if seen.get(&t.id).is_none_or(|s| s.0 < t.tick) {
                    seen.insert(t.id, (t.tick, u.nav.position, t.position));
                }
            }
        }
        let steps = [LOST_ROUND_STEP_M, 0.];
        for step in &steps[usize::from(f.seen)..] {
            let corrected = |(&id, &(_, eye, enemy)): (&u32, &(u32, Point, Point))| {
                let at = if f.seen {
                    f.shifted_to(enemy)
                } else {
                    f.step_from(eye, enemy, *step)
                };
                (id, at)
            };
            if let Some(at) = nearest(&mut seen.iter().map(corrected)) {
                return Some(at);
            }
        }
    }
    nearest(
        &mut own_men(a, units)
            .flat_map(|u| u.perception.threats_slice())
            .filter(|t| lately(a, t, tick) && !seen.contains_key(&t.id))
            .map(|t| (t.id, t.judged)),
    )
}

/// Remembers a round for the correction of the next one. One that burst out of sight does not
/// replace one that was seen. A round an officer asked for needs none: it goes where he points.
pub(super) fn note_fall(
    a: &mut Battery,
    units: &[Unit],
    terrain: Terrain<'_>,
    tick: u32,
    aim: Point,
    burst: Point,
    rng: &mut u64,
) {
    if a.requested {
        return;
    }
    let seen = own_men(a, units).any(|u| {
        let eye = u.body().eye_height();
        sightings(a, u, tick).next().is_some()
            && visible_t(terrain, u.nav.position, burst, eye, SMOKE_M)
    });
    if !seen && a.fall.as_ref().is_some_and(|f| f.seen) {
        return;
    }
    a.fall = Some(Fall {
        aim,
        burst,
        seen,
        error: (next_uniform(rng) + next_uniform(rng) - 1.) * RANGE_ERROR_MAX,
    });
}

#[cfg(test)]
#[path = "laying_tests.rs"]
mod tests;
