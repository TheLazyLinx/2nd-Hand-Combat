//! How a gun keeps to an area order (ADR 0022 §6): it goes quiet when its crew has seen no enemy
//! about the area for a while, and turns away to answer men who fire on it from the side.
//!
//! Invariants: reads only what the crew themselves see or remember; draws no randomness.

use super::{crew::angle_diff, targeting::*, MountRuntime};
use crate::{definitions::STEP, perception::Sighting, types::*, unit::Unit, world::WorldView};

/// A gun firing on an area where its crew sees nobody stops after this long (s, provisional).
const QUIET_AFTER_SECONDS: f64 = 75.0;
/// An enemy this far outside the ordered area still counts as in it (m, provisional).
const NEAR_AREA_M: f64 = 15.0;
/// How old a crewman's memory of an enemy may be to count as seeing him (s).
const FRESH_SECONDS: f64 = 1.0;
/// How long a gun turned on men firing at its crew stays on them after the last of them (s,
/// provisional).
const ANSWER_SECONDS: f64 = 10.0;

fn ticks(seconds: f64) -> u32 {
    (seconds / STEP).round() as u32
}

/// What a gun remembers of the area order it is carrying out.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ZoneWatch {
    order: Option<(Point, f64)>,
    /// Ticks it has been ready to fire on the area since anybody was seen there.
    unseen_ticks: u32,
    /// Until when it stays turned on men who fired on its crew.
    answering_until: u32,
}

/// The area the gun is ordered to fire on, by its squad's order or one its gunner heard.
fn ordered(mount: &MountRuntime, gunner: &Unit) -> Option<(Point, f64)> {
    mount.beaten_zone_order.or(gunner.combat.beaten_zone_order)
}

/// Brings the watch up to date for a gun whose gunner is ready at it.
pub(super) fn watch(
    mount: &mut MountRuntime,
    g_idx: usize,
    units: &[Unit],
    observations: &[Vec<Sighting>],
    tick: u32,
) {
    let order = ordered(mount, &units[g_idx]);
    if order != mount.zone_watch.order {
        mount.zone_watch = ZoneWatch {
            order,
            ..ZoneWatch::default()
        };
    }
    let Some((center, radius)) = order else {
        return;
    };
    let about = |p: Point| p.distance(center) <= radius + NEAR_AREA_M;
    let seen =
        mount.crew.iter().any(|&c| {
            observations[c].iter().any(|s| about(s.position))
                || units[c].perception.threats_slice().iter().any(|t| {
                    tick.saturating_sub(t.tick) <= ticks(FRESH_SECONDS) && about(t.position)
                })
        });
    if seen {
        mount.zone_watch.unseen_ticks = 0;
    } else if !holding_fire(mount, g_idx, units, &observations[g_idx], tick) {
        mount.zone_watch.unseen_ticks = mount.zone_watch.unseen_ticks.saturating_add(1);
    }
}

/// The ordered area while it is worth firing on.
pub(super) fn live(mount: &MountRuntime) -> Option<(Point, f64)> {
    mount
        .zone_watch
        .order
        .filter(|_| mount.zone_watch.unseen_ticks < ticks(QUIET_AFTER_SECONDS))
}

/// What a gun ordered to fire on `zone` does now: a crew under fire answers first, turning the
/// gun if it must, and returns to its area once nobody has fired on it for a while.
pub(super) fn select_target(
    mount: &mut MountRuntime,
    g_idx: usize,
    world: WorldView<'_>,
    observed: &[Sighting],
    (center, radius): (Point, f64),
    trained: bool,
) -> TargetDecision {
    let half_arc = mount.spec.traverse_half_arc_rad();
    let answer = select_direct_target(mount, g_idx, world, observed, half_arc, true);
    if !matches!(answer, TargetDecision::None) {
        mount.zone_watch.answering_until = world.tick.saturating_add(ticks(ANSWER_SECONDS));
        return answer;
    }
    let bearing = (center.y - mount.position.y).atan2(center.x - mount.position.x);
    if world.tick < mount.zone_watch.answering_until
        && angle_diff(bearing, mount.facing_rad) > half_arc
    {
        return TargetDecision::None;
    }
    select_beaten_zone_target(mount, g_idx, world, center, radius, half_arc, trained)
}

#[cfg(test)]
#[path = "zone_tests.rs"]
mod tests;
