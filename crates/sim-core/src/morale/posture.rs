//! Fire postures (ADR 0025): with doctrine `firePosture: auto`, a soldier who has stopped to
//! fight takes the lowest posture (prone, then kneeling, then standing) from which he still sees
//! and can shoot his primary known threat, and stands to move; a forced `standing`, `kneeling`, or
//! `prone` doctrine holds that posture whenever he is stopped. Repositioning scores candidate
//! cells in the posture he would take there.
//!
//! Invariants:
//! - Reads only the unit's own perception memory and static terrain; never an unseen enemy.
//! - "Sees and can shoot" means the posture's eye and muzzle rays to the target are open
//!   (`map::exposed_t` geometry) and spotting through vegetation costs no more than standing, so
//!   a lower posture is never chosen at the cost of seeing the threat less well.
//! - Units without a prone spec only ever stand; a spec without kneeling chooses prone or
//!   standing. Pinned soldiers go prone through the morale latch, not through this module.
//! - Pure functions of unit state, terrain, and tick: no RNG.

use crate::{
    definitions::{UnitSpec, STEP, TUNING},
    map,
    morale::posture_def,
    terrain::Terrain,
    types::{Behavior, FirePosture, Point, Stance},
    unit::Unit,
};

/// Seconds between posture re-checks for a stopped soldier (staggered by unit ID).
const POSTURE_CHECK_SECONDS: f64 = 0.5;
/// Inside this range (or the doctrine's charge distance, if larger) an `auto` soldier fights
/// upright: he fires at once and stays ready for a rush instead of getting down first.
pub(crate) const POSTURE_CLOSE_RANGE_M: f64 = 25.0;

/// Postures from lowest to highest that `standing` offers, with their body geometry.
fn postures(standing: &'static UnitSpec) -> impl Iterator<Item = (Stance, &'static UnitSpec)> {
    let prone = standing.prone;
    let low = prone.map(|p| (Stance::Prone, p.posture));
    let kneel = prone
        .and_then(|p| p.kneeling)
        .map(|k| (Stance::Kneeling, k));
    low.into_iter()
        .chain(kneel)
        .chain(std::iter::once((Stance::Standing, standing)))
}

/// The lowest posture at `at` with open eye and muzzle rays to a target at `target` that sees it
/// no worse than standing does (vegetation spotting cost), or `None` when even standing has no
/// open line. Detection range and concealment are left to perception.
pub(crate) fn lowest_firing_posture(
    terrain: Terrain<'_>,
    at: Point,
    standing: &'static UnitSpec,
    target: Point,
    target_def: &UnitSpec,
) -> Option<(Stance, &'static UnitSpec)> {
    let mut standing_cost = None;
    postures(standing).find(|&(stance, def)| {
        if !map::exposed_t(terrain, at, target, def, target_def, true) {
            return false;
        }
        if stance == Stance::Standing {
            return true;
        }
        let standing_cost = *standing_cost
            .get_or_insert_with(|| map::spotting_cost_t(terrain, at, target, standing, target_def));
        map::spotting_cost_t(terrain, at, target, def, target_def) <= standing_cost + 1e-9
    })
}

/// The posture `standing` would fire from at `at` under doctrine `policy`, with its body, or
/// `None` when that posture has no open line to `target`. `Auto` is `lowest_firing_posture`.
pub(crate) fn firing_posture_at(
    terrain: Terrain<'_>,
    policy: FirePosture,
    at: Point,
    standing: &'static UnitSpec,
    target: Point,
    target_def: &UnitSpec,
) -> Option<(Stance, &'static UnitSpec)> {
    let forced = match policy {
        FirePosture::Auto => {
            return lowest_firing_posture(terrain, at, standing, target, target_def)
        }
        FirePosture::Standing => Stance::Standing,
        FirePosture::Kneeling => Stance::Kneeling,
        FirePosture::Prone => Stance::Prone,
    };
    let body = posture_def(standing, forced);
    map::exposed_t(terrain, at, target, body, target_def, true).then_some((forced, body))
}

/// True while `u` has stopped with a fight to take up: not moving, not running, charging, or in
/// close combat, and holding no goal it has yet to reach.
fn stopped_to_fight(u: &Unit, moved: bool) -> bool {
    !moved
        && matches!(
            u.combat.behavior,
            Behavior::Engaging
                | Behavior::Defending
                | Behavior::Searching
                | Behavior::Advancing
                | Behavior::Pinned
        )
        && u.nav
            .goal
            .is_none_or(|g| g.distance(u.nav.position) <= TUNING.advance_arrive_distance)
}

/// The fire posture `u` should hold this tick, given the posture it is in or moving to
/// (`current`). Under `auto`, stands a soldier who moves, knows no threat, or has one within
/// `POSTURE_CLOSE_RANGE_M` or his charge distance; otherwise re-checks the lowest firing posture
/// every `POSTURE_CHECK_SECONDS` and keeps `current` in between.
pub(crate) fn fire_stance(
    u: &Unit,
    terrain: Terrain<'_>,
    tick: u32,
    moved: bool,
    current: Stance,
) -> Stance {
    if u.standing_def.prone.is_none() || !stopped_to_fight(u, moved) {
        return Stance::Standing;
    }
    match u.doctrine.fire_posture {
        FirePosture::Auto => {}
        FirePosture::Standing => return Stance::Standing,
        FirePosture::Kneeling => return Stance::Kneeling,
        FirePosture::Prone => return Stance::Prone,
    }
    let Some(threat) = u.perception.primary() else {
        return Stance::Standing;
    };
    let close = POSTURE_CLOSE_RANGE_M.max(u.doctrine.charge_distance);
    if threat.position.distance(u.nav.position) <= close {
        return Stance::Standing;
    }
    let period = (POSTURE_CHECK_SECONDS / STEP).round().max(1.0) as u32;
    if !tick.wrapping_add(u.placement.id).is_multiple_of(period) {
        return current;
    }
    lowest_firing_posture(
        terrain,
        u.nav.position,
        u.standing_def,
        threat.position,
        threat.def,
    )
    .map_or(Stance::Standing, |(stance, _)| stance)
}

/// Starts a soldier whose doctrine forces `kneeling` or `prone` in that posture: he took up his
/// position before the battle opened, so he does not spend its first second getting down in view.
/// Units without a prone spec or morale keep standing; `auto` and `standing` are unchanged.
pub(crate) fn start_in_doctrine_posture(u: &mut Unit) {
    let stance = match u.doctrine.fire_posture {
        FirePosture::Prone => Stance::Prone,
        FirePosture::Kneeling => Stance::Kneeling,
        FirePosture::Auto | FirePosture::Standing => return,
    };
    let Some(prone) = u.standing_def.prone else {
        return;
    };
    let Some(m) = u.morale.as_mut() else {
        return;
    };
    m.stance = match stance {
        Stance::Kneeling if prone.kneeling.is_none() => return,
        other => other,
    };
    u.def = posture_def(u.standing_def, m.stance);
}
