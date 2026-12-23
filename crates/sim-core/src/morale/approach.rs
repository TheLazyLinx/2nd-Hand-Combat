//! Movement under fire (ADR 0025 §6): how a moving soldier carries himself once a known enemy
//! could see him. Out of the enemy's view he walks upright; about to break into view he crawls
//! the last metres into a firing position the enemy can see (goal within `LOOKAHEAD_M`), or steps
//! crouched onto seen ground that goes on beyond; in view but not under fire he moves crouched
//! (kneeling body); in view and under fire he advances by rushes, running upright and then
//! dropping prone, with the two halves of the squad (odd and even IDs) alternating. A man down
//! is still Advancing; doctrine `fireWhileRushing` (see `item_actions`) lets him fire from
//! there, and `fireWhileMoving` keeps its meaning for shooting on the move.
//!
//! Invariants:
//! - Reads only the unit's own perception memory, its suppression, and static terrain.
//! - "Could see him" is `map::exposed_t` from the remembered threat to the soldier's standing
//!   body (geometry only); detection stays with perception.
//! - Applies only to Advancing, Searching, or Investigating soldiers with a goal still to reach,
//!   a known threat beyond `POSTURE_CLOSE_RANGE_M` (or charge distance), low postures in their
//!   spec, and no Close Order doctrine (`formationOverCover` marches upright).
//! - Pure functions of unit state, terrain, and tick: no RNG.

use crate::{
    definitions::{STEP, TUNING},
    map,
    morale::posture::POSTURE_CLOSE_RANGE_M,
    terrain::Terrain,
    types::{Behavior, Point, Stance},
    unit::{Body, Unit},
};

/// A moving soldier's carriage under the threat of fire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Approach {
    #[default]
    Upright,
    Crouch,
    Crawl,
    /// Rushing since `since`: run upright for `RUSH_SECONDS`, then down for `DOWN_SECONDS`.
    Rush {
        since: u32,
    },
}

/// How far ahead along his way a hidden soldier looks for ground the enemy can see; a goal this
/// close is a firing position he crawls into.
const LOOKAHEAD_M: f64 = 8.0;
/// Seconds of a rush spent running upright, then lying down (dropping, firing, rising).
const RUSH_SECONDS: f64 = 7.0;
const DOWN_SECONDS: f64 = 5.0;
/// Running pace while rushing, relative to walking.
pub(crate) const RUSH_SPEED_MULTIPLIER: f64 = 1.6;
/// Seconds between approach re-checks for a moving soldier (staggered by unit ID).
const APPROACH_CHECK_SECONDS: f64 = 0.5;

fn ticks(seconds: f64) -> u32 {
    (seconds / STEP).round().max(1.0) as u32
}

/// True while a rushing soldier is in the down part of his cycle: stationary and prone. Odd IDs
/// start their cycle down, so half a squad lies down while the other half runs.
pub(crate) fn rush_down(approach: Approach, id: u32, tick: u32) -> bool {
    let Approach::Rush { since } = approach else {
        return false;
    };
    let (run, down) = (ticks(RUSH_SECONDS), ticks(DOWN_SECONDS));
    let offset = if id % 2 == 1 { run } else { 0 };
    (tick.saturating_sub(since) + offset) % (run + down) >= run
}

/// Movement multiplier for the approach: running while rushing; stopped while down, dropping,
/// or getting up (`changing_stance`), so a rush moves only on the soldier's feet.
pub(crate) fn movement_multiplier(
    approach: Approach,
    id: u32,
    tick: u32,
    changing_stance: bool,
) -> f64 {
    match approach {
        Approach::Rush { .. } if changing_stance || rush_down(approach, id, tick) => 0.0,
        Approach::Rush { .. } => RUSH_SPEED_MULTIPLIER,
        _ => 1.0,
    }
}

/// The body the approach moves in.
pub(crate) fn stance(approach: Approach, id: u32, tick: u32) -> Stance {
    match approach {
        Approach::Upright => Stance::Standing,
        Approach::Crouch => Stance::Kneeling,
        Approach::Crawl => Stance::Prone,
        Approach::Rush { .. } if rush_down(approach, id, tick) => Stance::Prone,
        Approach::Rush { .. } => Stance::Standing,
    }
}

/// The ID that sets the beat of `u`'s rushes: his own, or that of the gunner whose gun he helps
/// to drag.
pub(crate) fn beat_id(u: &Unit) -> u32 {
    u.combat
        .drags_with
        .map_or(u.placement.id, |(gunner, _)| gunner)
}

/// The goal `u` is still moving to, when it moves the way this module governs.
fn moving_goal(u: &Unit) -> Option<Point> {
    if u.doctrine.formation_over_cover
        || !matches!(
            u.combat.behavior,
            Behavior::Advancing | Behavior::Searching | Behavior::Investigating
        )
    {
        return None;
    }
    u.nav
        .goal
        .filter(|g| g.distance(u.nav.position) > TUNING.advance_arrive_distance)
}

/// The approach `u` should take this tick, given its current one and whether it is under fire
/// (`suppressed`). `Upright` when `u` is not moving under this module's rules.
pub(crate) fn choose(
    u: &Unit,
    terrain: Terrain<'_>,
    tick: u32,
    current: Approach,
    suppressed: bool,
) -> Approach {
    if u.standing_def.prone.is_none() {
        return Approach::Upright;
    }
    if let Some((gunner, his)) = u.combat.drags_with {
        if gunner != u.placement.id {
            return his;
        }
    }
    let Some(goal) = moving_goal(u) else {
        return Approach::Upright;
    };
    let Some(threat) = u.perception.primary() else {
        return Approach::Upright;
    };
    let pos = u.nav.position;
    let close = POSTURE_CLOSE_RANGE_M.max(u.doctrine.charge_distance);
    if threat.position.distance(pos) <= close {
        return Approach::Upright;
    }
    if !tick
        .wrapping_add(u.placement.id)
        .is_multiple_of(ticks(APPROACH_CHECK_SECONDS))
    {
        return current;
    }
    let seen_at = |p: Point| {
        map::exposed_t(
            terrain,
            threat.position,
            p,
            threat.body,
            Body::upright(u.standing_def),
            true,
        )
    };
    if !seen_at(pos) {
        // Still hidden: crawl into a firing position the enemy can see; step crouched onto
        // seen ground that goes on beyond it; otherwise walk upright in the dead ground.
        let to_goal = goal.distance(pos);
        if to_goal <= LOOKAHEAD_M {
            return if seen_at(goal) {
                Approach::Crawl
            } else {
                Approach::Upright
            };
        }
        let step = LOOKAHEAD_M / to_goal;
        let ahead = Point {
            x: pos.x + (goal.x - pos.x) * step,
            y: pos.y + (goal.y - pos.y) * step,
        };
        return if seen_at(ahead) {
            Approach::Crouch
        } else {
            Approach::Upright
        };
    }
    match current {
        Approach::Rush { .. } => current,
        _ if suppressed => Approach::Rush { since: tick },
        Approach::Crawl => Approach::Crawl,
        _ => Approach::Crouch,
    }
}
