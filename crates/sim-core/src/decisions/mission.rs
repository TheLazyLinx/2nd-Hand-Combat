//! Mission doctrine filter (ADR 0014 §9, schema v5): `patrol` accepts every proposal (pre-v5
//! behaviour); `hold` accepts only proposals whose goal, and the way there, stay within the
//! reposition radius of the unit's placement (withdrawal is always allowed) and otherwise holds
//! at, or returns to, the placement. A spot close by on the far side of a wall is no use to a man
//! who must leave his post to walk round to it.
//!
//! Invariant: with `Mission::Patrol`, `allows` is always `true` and `hold_position` is never
//! called, so pre-v5 decisions and fingerprints are unchanged.

use super::{Decision, DecisionContext};
use crate::{navigation::Route, types::*};

#[inline]
fn holding(ctx: &DecisionContext<'_>) -> bool {
    ctx.input.unit.doctrine.mission == Mission::Hold
}

/// Radius around the placement a `hold` unit may use: its `TacticsSpec.reposition_radius`.
#[inline]
fn hold_radius(ctx: &DecisionContext<'_>) -> f64 {
    ctx.input.unit.def.tactics.reposition_radius
}

/// True when the proposal is compatible with the unit's mission.
pub(super) fn allows(ctx: &DecisionContext<'_>, decision: &Decision) -> bool {
    // Withdrawal and counter-charges may leave the post (ADR 0015 §8).
    if !holding(ctx)
        || matches!(
            decision.behavior,
            Behavior::FallingBack | Behavior::Charging
        )
    {
        return true;
    }
    decision.goal.is_none_or(|goal| near_post(ctx, goal))
        && (decision.route.as_ref()).is_none_or(|way| keeps_to_post(ctx, way))
}

/// `p` lies within the radius of his post a `hold` unit may use; anywhere does for `patrol`.
pub(super) fn near_post(ctx: &DecisionContext<'_>, p: Point) -> bool {
    !holding(ctx) || p.distance(ctx.input.unit.placement.position) <= hold_radius(ctx) + 1e-9
}

/// The whole of `way` lies within that radius.
pub(super) fn keeps_to_post(ctx: &DecisionContext<'_>, way: &Route) -> bool {
    let post = ctx.input.unit.placement.position;
    !holding(ctx) || way.stays_within(post, hold_radius(ctx) + 1e-9)
}

/// Mission fallback when no compatible proposal exists; `None` for `patrol` (use patrol logic).
pub(super) fn hold_position(ctx: &DecisionContext<'_>) -> Option<Decision> {
    if !holding(ctx) {
        return None;
    }
    let me = ctx.input.unit;
    let anchor = me.placement.position;
    if me.nav.position.distance(anchor) > hold_radius(ctx) {
        return Some(Decision::move_to(
            Behavior::Advancing,
            anchor,
            None,
            me.nav.patrol_index,
            None,
        ));
    }
    let behavior = if ctx.threat.is_some() {
        Behavior::Defending
    } else {
        Behavior::Searching
    };
    Some(Decision::hold(behavior, None, me.nav.patrol_index))
}
