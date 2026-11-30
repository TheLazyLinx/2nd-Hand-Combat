//! Charge proposal (ADR 0015 §8): a Steady soldier with a melee-capable weapon charges when its
//! nearest known (`Seen` or `Reported`) enemy is within `charge_distance`, and keeps charging
//! until it loses that enemy beyond `charge_lose_target_factor × charge_distance`.
//!
//! Invariant: reads only the unit's own threat memory, never an unseen enemy's live position.
//! `charge_distance == 0` (the default) never proposes anything, so pre-v5 doctrine is unchanged.

use super::{Decision, DecisionContext};
use crate::{definitions::MELEE, types::*};

pub(super) fn propose(ctx: &DecisionContext<'_>) -> Option<Decision> {
    let me = ctx.input.unit;
    let distance = me.doctrine.charge_distance;
    if distance <= 0.0 || !crate::melee::can_melee(me) {
        return None;
    }
    let pos = me.nav.position;
    let (target, d) = ctx
        .threats
        .iter()
        .map(|t| (t.position, t.position.distance(pos)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    if me.combat.behavior == Behavior::Charging {
        if d > distance * MELEE.charge_lose_target_factor {
            return None;
        }
    } else {
        if d > distance {
            return None;
        }
        // Only Steady soldiers start a charge; tired soldiers do not (ADR 0014 §6, ADR 0015 §8).
        if let Some(m) = &me.morale {
            if m.kind() != MoraleStateKind::Steady || m.exertion > MELEE.charge_max_start_exertion {
                return None;
            }
        }
    }
    Some(Decision::move_to(
        Behavior::Charging,
        target,
        None,
        me.nav.patrol_index,
        None,
    ))
}
