//! Field binoculars (ADR 0028): when a soldier carrying `binoculars-1914` has them up, and what a
//! friendly observer with them up adds to a heavy MG's ranging.
//!
//! Invariants:
//! - `update` runs once a tick, first in the perception stage, and draws no randomness. It reads
//!   only the soldier's own state and his movement last tick, never an enemy's.
//! - Glasses are up only while the soldier can act, did not move last tick, is not pinned, broken
//!   or surrendered, is not charging, in melee or routing, and has not fired, thrown or struck
//!   within the reveal window (`revealed_until`). Otherwise his spotting range is his posture's.
//! - A soldier without binoculars always has `optics_range == 0.0`, so battles without them are
//!   bit-identical to battles before ADR 0028.
//! - Binoculars only lengthen sight (`Unit::spotting_range` takes the larger range); line of
//!   sight, vegetation and conspicuity apply exactly as for the naked eye.

use crate::{
    aim::BEATEN_ZONE_AIM_HEIGHT_M,
    definitions::ww1::ITEM_BINOCULARS,
    map,
    morale::noise::effective_voice_range,
    terrain::Terrain,
    types::{is_hostile, Behavior, MoraleStateKind, Point},
    unit::Unit,
};

/// Spotting range with binoculars up (ADR 0028, provisional): 300 m by eye, 450 m with glasses.
pub(crate) const BINOCULAR_SPOTTING_RANGE_M: f64 = 450.0;

/// Whether `u` has his binoculars up this tick.
pub(crate) fn glasses_up(u: &Unit, moved_last_tick: bool, tick: u32) -> bool {
    u.can_act()
        && !moved_last_tick
        && tick >= u.combat.revealed_until
        && !matches!(
            u.combat.behavior,
            Behavior::Charging | Behavior::Melee | Behavior::Routing | Behavior::Pinned
        )
        && !u.morale.as_ref().is_some_and(|m| {
            matches!(
                m.kind(),
                MoraleStateKind::Pinned | MoraleStateKind::Broken | MoraleStateKind::Surrendered
            )
        })
        && u.inventory.count_item(ITEM_BINOCULARS) > 0
}

/// Sets every soldier's `optics_range` for this tick from his own state and `moved` (last tick's
/// movement flags, indexed like `units`).
pub(crate) fn update(units: &mut [Unit], moved: &[bool], tick: u32) {
    for (i, u) in units.iter_mut().enumerate() {
        let moved_last_tick = moved.get(i).copied().unwrap_or(false);
        u.perception.optics_range = if glasses_up(u, moved_last_tick, tick) {
            BINOCULAR_SPOTTING_RANGE_M
        } else {
            0.0
        };
    }
}

/// True when a friendly soldier other than the gunner has binoculars up, stands within effective
/// voice range of the gunner (to call the correction under the gun's din), is within binocular
/// range of `strike`, and sees the ground there from his own eye (ADR 0028). The gun's ranging then
/// corrects as if the gunner had seen the strike himself (`GunLay::after_burst`).
pub(crate) fn observer_sees_strike(
    units: &[Unit],
    terrain: Terrain<'_>,
    gunner: usize,
    strike: Point,
) -> bool {
    let g = &units[gunner];
    units.iter().enumerate().any(|(i, o)| {
        i != gunner
            && o.perception.optics_range > 0.0
            && o.can_act()
            && !is_hostile(o.placement.faction, g.placement.faction)
            && o.nav.position.distance(g.nav.position) <= effective_voice_range(o, g)
            && o.nav.position.distance(strike) <= o.perception.optics_range
            && map::visible_t(
                terrain,
                o.nav.position,
                strike,
                o.body().eye_height(),
                BEATEN_ZONE_AIM_HEIGHT_M,
            )
    })
}

#[cfg(test)]
#[path = "optics_tests.rs"]
mod tests;
