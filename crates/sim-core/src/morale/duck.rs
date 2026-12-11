//! Ducking between shots (ADR 0027 Phase 3): a soldier settled in a fit over cover, or laying a
//! gun behind a parapet, gets down below his cover whenever he could not fire anyway, and rises
//! in time to be back on his weapon when it is ready.
//!
//! Invariants:
//! - He ducks only if his ducked body is hidden from his primary known threat's eye; cover that
//!   would not hide him is no reason to get down. A gunner who knows no threat yet keeps down.
//! - "Could not fire anyway": a rifleman while his weapon cycles or reloads (any action cooldown
//!   or reload outlasting the rise) or while he has no enemy to engage; a gunner while his gun
//!   reloads, clears a jam, cools, or has nothing to fire at or holds fire. A soldier with no
//!   target keeps watch: down `WATCH_DOWN_SECONDS`, up `WATCH_UP_SECONDS`, staggered by unit ID;
//!   a gun crew holding fire under `HoldFire` lies concealed and keeps none until released.
//!   A soldier waiting on a volley command has his rifle presented and stays up.
//! - Rising takes `RISE_SECONDS`, during which he cannot fire. A rise timed against a cooldown
//!   ends when the weapon is ready, so cycling and reloading cost no extra time.
//! - While ducked he is not looking: perception holds the sightings he had when he got down.
//! - Pure functions of unit state, terrain, and tick: no RNG.

use super::{id_spread, posture::postures, posture::Fit, posture_def};
use crate::{
    definitions::STEP,
    map,
    terrain::Terrain,
    types::Behavior,
    unit::{Body, Unit},
};

/// Getting back up on the weapon from a duck (provisional).
pub(crate) const RISE_SECONDS: f64 = 0.4;
/// With no target, how long he keeps his head down between looks (provisional).
pub(crate) const WATCH_DOWN_SECONDS: f64 = 3.0;
/// With no target, how long each look over the cover lasts (provisional).
pub(crate) const WATCH_UP_SECONDS: f64 = 1.5;

#[inline]
fn ticks(seconds: f64) -> u32 {
    (seconds / STEP).round().max(1.0) as u32
}

/// The crouch `u` takes this tick while settled in `fit`: ducked below his cover when he could
/// not fire anyway and it hides him, otherwise the fit's own. Getting up from a duck starts his
/// rise.
pub(crate) fn settled_crouch(u: &mut Unit, terrain: Terrain<'_>, tick: u32, fit: Fit) -> f64 {
    let rise = ticks(RISE_SECONDS);
    if fit.covered && wants_down(u, tick, rise) {
        let crouch = ducked_crouch(u, fit);
        if u.combat.duck.ducked || hidden_when_ducked(u, terrain, fit, crouch) {
            u.combat.duck.ducked = true;
            return crouch;
        }
        return fit.crouch;
    }
    if u.combat.duck.ducked {
        u.combat.duck.ducked = false;
        u.combat.duck.risen_tick = tick + rise;
        u.combat.set_attack_cooldown(rise);
    }
    fit.crouch
}

/// Ends any duck without a rise: the soldier is changing posture, moving, or out of the fight.
pub(crate) fn stand_down(u: &mut Unit) {
    u.combat.duck.ducked = false;
}

/// True when `u` could not fire before a rise from a duck would be over anyway.
fn wants_down(u: &Unit, tick: u32, rise: u32) -> bool {
    let duck = u.combat.duck;
    let (busy_until, wants_up, keeps_watch) = match u.combat.gun_sight {
        Some(_) => (
            duck.gun_busy_until,
            duck.gun_wants_up,
            !duck.gun_holding_fire,
        ),
        None => (
            rifle_busy_until(u, tick),
            u.combat.behavior == Behavior::Engaging,
            true,
        ),
    };
    busy_until > tick + rise || (!wants_up && !(keeps_watch && watching(u.placement.id, tick)))
}

/// Tick a rifleman's weapon is next ready: his action cooldown and any reload under way.
fn rifle_busy_until(u: &Unit, tick: u32) -> u32 {
    u.combat
        .weapons
        .iter()
        .map(|w| w.reload_until)
        .fold(tick + u.combat.action_cooldown, u32::max)
}

/// True during the looks of a soldier keeping watch with no target.
fn watching(id: u32, tick: u32) -> bool {
    let down = ticks(WATCH_DOWN_SECONDS);
    let period = down + ticks(WATCH_UP_SECONDS);
    (tick + id_spread(id, period)) % period >= down
}

/// The crouch of `fit`'s posture that lowers him to his lowest posture's height.
fn ducked_crouch(u: &Unit, fit: Fit) -> f64 {
    let spec = posture_def(u.standing_def, fit.stance);
    let lowest = postures(u.standing_def).next().map_or(spec, |(_, def)| def);
    (spec.body_height - lowest.body_height).max(fit.crouch)
}

/// True when the eye of `u`'s primary threat cannot see the top of his ducked body, or when he
/// knows no threat (a gunner behind his parapet with nothing to fire at keeps his head down).
fn hidden_when_ducked(u: &Unit, terrain: Terrain<'_>, fit: Fit, crouch: f64) -> bool {
    let Some(threat) = u.perception.primary() else {
        return true;
    };
    let ducked = Body {
        spec: posture_def(u.standing_def, fit.stance),
        crouch,
    };
    !map::visible_t(
        terrain,
        threat.position,
        u.nav.position,
        threat.body.eye_height(),
        ducked.body_height(),
    )
}
