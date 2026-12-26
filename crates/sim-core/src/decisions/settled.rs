//! When a halted soldier stays in the spot he has, rather than getting up to tidy the line or to
//! look for a better one (ADR 0018 §3 and ADR 0031 §5, amendments of 23 December 2026).
//!
//! Invariants:
//! - Reads only his own state, his remembered main threat and the terrain. No RNG.
//! - Never holds back a withdrawal, a charge, an order or a march: those are decided first.

use super::{Decision, DecisionContext};
use crate::{
    formations::{FormationDirective, FORMATION_LOCAL_COVER_RADIUS_M},
    types::{Behavior, Mission, Point},
    unit::Unit,
};

/// How far from his place in the line a sheltered man may be before he goes back to it: twice
/// what an unsheltered man is allowed, so a line that shifts a little does not pull him out.
const SHELTERED_SLOT_RADIUS_M: f64 = 2.0 * FORMATION_LOCAL_COVER_RADIUS_M;

/// He stays out of his place in the line, `slot_dist` away, because he has shelter here and his
/// squad is not marching off. Close Order (`formation_over_cover`) keeps its ranks regardless.
pub(super) fn keeps_shelter(
    ctx: &DecisionContext<'_>,
    form: &FormationDirective,
    slot_dist: f64,
) -> bool {
    !form.formation_over_cover
        && !form.leader_moving
        && slot_dist <= SHELTERED_SLOT_RADIUS_M
        && in_shelter(ctx)
}

/// A man standing still does not set off after his marching squad for less than this: he waits
/// until there is a pace or two to go, then walks it in one.
const MIN_START_M: f64 = 1.2;

/// He is walking already, or his place `slot_dist` metres off is far enough to set off for.
pub(super) fn worth_starting(me: &Unit, slot_dist: f64) -> bool {
    me.nav.movement_multiplier > 0.0 || slot_dist >= MIN_START_M
}

/// How long a halted man keeps watching for an enemy who has gone out of sight before he goes to
/// look for him or marches on (provisional). Half of `TUNING.memory_expiry_ticks`: were it as long,
/// he would have forgotten the enemy by then and never go to look.
const WATCH_SECONDS: f64 = 5.0;

/// He has halted, sees nobody now, and saw an enemy or was hit less than `WATCH_SECONDS` ago: the
/// enemy has most likely only ducked, so he stays where he can fire when he shows himself again.
pub(super) fn watches(ctx: &DecisionContext<'_>) -> bool {
    let me = ctx.input.unit;
    let since = me.perception.last_contact;
    ctx.input.visible_enemy.is_none()
        && me.nav.goal.is_none()
        && since > 0
        && f64::from(ctx.input.tick.saturating_sub(since)) * crate::definitions::STEP
            < WATCH_SECONDS
}

/// A man in formation on his way to a spot within `radius` of his place `slot` goes on to it when
/// the enemy drops out of sight, instead of stopping in the open half way.
pub(super) fn sees_it_through(
    ctx: &DecisionContext<'_>,
    slot: Point,
    radius: f64,
) -> Option<Decision> {
    let me = ctx.input.unit;
    let on_his_way = ctx.input.visible_enemy.is_none()
        && me.combat.behavior == Behavior::Advancing
        && me.en_route();
    let goal = me.nav.goal.filter(|g| g.distance(slot) <= radius + 1e-9)?;
    on_his_way
        .then(|| Decision::move_to(Behavior::Advancing, goal, None, me.nav.patrol_index, None))
}

/// He lies in a finished pit whose berm stands between him and `ctx.threat`, or knows no threat.
pub(super) fn in_pit(ctx: &DecisionContext<'_>) -> bool {
    let me = ctx.input.unit;
    me.combat.scrape.is_some_and(|pit| {
        ctx.threat
            .is_none_or(|t| pit.shields_from(me.nav.position, t.position))
    })
}

/// He is dug in where he was told to hold: he does not climb out to look for a lost contact.
pub(super) fn holds_pit(ctx: &DecisionContext<'_>) -> bool {
    ctx.input.unit.doctrine.mission == Mission::Hold && in_pit(ctx)
}

/// He has a pit, or cover from his main known threat: worth more than an even line.
fn in_shelter(ctx: &DecisionContext<'_>) -> bool {
    in_pit(ctx)
        || ctx.threat.is_some_and(|t| {
            crate::morale::in_cover_from(ctx.terrain, ctx.input.unit, t.position, t.body)
        })
}

#[cfg(test)]
#[path = "settled_tests.rs"]
mod tests;
