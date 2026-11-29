//! Mission doctrine filter (ADR 0014 §9, schema v5): `patrol` accepts every proposal (pre-v5
//! behaviour); `hold` accepts only proposals whose goal stays within the reposition radius of
//! the unit's placement (withdrawal is always allowed) and otherwise holds at, or returns to,
//! the placement.
//!
//! Invariant: with `Mission::Patrol`, `allows` is always `true` and `hold_position` is never
//! called, so pre-v5 decisions and fingerprints are unchanged.

use super::{Decision, DecisionContext};
use crate::{definitions::TUNING, types::*};

#[inline]
fn holding(ctx: &DecisionContext<'_>) -> bool {
    ctx.input.unit.doctrine.mission == Mission::Hold
}

/// Radius around the placement a `hold` unit may use. Provisional: `TUNING.reposition_radius`
/// until the per-unit `TacticsSpec` lands (ADR 0016 §2).
#[inline]
fn hold_radius() -> f64 {
    TUNING.reposition_radius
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
    let anchor = ctx.input.unit.placement.position;
    decision
        .goal
        .is_none_or(|goal| goal.distance(anchor) <= hold_radius() + 1e-9)
}

/// Mission fallback when no compatible proposal exists; `None` for `patrol` (use patrol logic).
pub(super) fn hold_position(ctx: &DecisionContext<'_>) -> Option<Decision> {
    if !holding(ctx) {
        return None;
    }
    let me = ctx.input.unit;
    let anchor = me.placement.position;
    if me.nav.position.distance(anchor) > hold_radius() {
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
