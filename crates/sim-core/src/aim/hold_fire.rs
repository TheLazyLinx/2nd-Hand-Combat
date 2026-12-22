//! `FireDiscipline::HoldFire` release rule, shared by riflemen (`item_actions`) and emplaced heavy
//! MGs (`mounts::targeting`). A rifleman ordered to fire on a zone turns on the same enemies
//! (`aim::select`).
//!
//! Invariants: reads only the soldier's own sightings (fog-safe) and draws no randomness. A held
//! soldier or gun crew fires only once an observed enemy has fired on one of its own soldiers
//! within `fire_target_memory_seconds`, or an observed enemy is within
//! `HOLD_FIRE_CLOSE_RANGE_M`; then it selects targets normally.

use crate::{
    definitions::{STEP, TUNING},
    perception::Sighting,
    types::{FireDiscipline, Point},
    unit::Unit,
};

/// An observed enemy this close releases held fire regardless of who it is shooting at.
pub(crate) const HOLD_FIRE_CLOSE_RANGE_M: f64 = 25.0;

/// True when `enemy` fired on a soldier for whom `is_own(id)` holds within
/// `fire_target_memory_seconds` of `tick`.
pub(crate) fn fired_on(enemy: &Unit, is_own: impl Fn(u32) -> bool, tick: u32) -> bool {
    let window = (TUNING.fire_target_memory_seconds / STEP).round() as u32;
    enemy
        .combat
        .fire_target
        .is_some_and(|(id, at)| tick.saturating_sub(at) <= window && is_own(id))
}

/// True when `FireDiscipline::HoldFire` keeps rifleman `u` silent this tick.
pub(crate) fn holding(u: &Unit, units: &[Unit], observed: &[Sighting], tick: u32) -> bool {
    u.doctrine.fire_discipline == FireDiscipline::HoldFire
        && !released(
            u.nav.position,
            |id| id == u.placement.id,
            units,
            observed,
            tick,
        )
}

/// True when held fire is released for soldiers at `position` (see the module invariants).
pub(crate) fn released(
    position: Point,
    is_own: impl Fn(u32) -> bool,
    units: &[Unit],
    observed: &[Sighting],
    tick: u32,
) -> bool {
    observed
        .iter()
        .any(|s| threatens(&units[s.index], position, &is_own, tick))
}

/// True when `enemy` threatens soldiers at `position`: he is within `HOLD_FIRE_CLOSE_RANGE_M`, or
/// has just fired on one of them.
pub(crate) fn threatens(
    enemy: &Unit,
    position: Point,
    is_own: impl Fn(u32) -> bool,
    tick: u32,
) -> bool {
    position.distance(enemy.nav.position) <= HOLD_FIRE_CLOSE_RANGE_M + 1e-9
        || fired_on(enemy, is_own, tick)
}

#[cfg(test)]
#[path = "hold_fire_tests.rs"]
mod tests;
