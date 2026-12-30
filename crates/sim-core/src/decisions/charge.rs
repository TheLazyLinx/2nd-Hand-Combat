//! Charge proposal (ADR 0015 §8): a Steady or Wary soldier with a melee-capable weapon charges when
//! his nearest known (`Seen` or `Reported`) enemy is within `charge_distance`, and keeps charging
//! until it loses that enemy beyond `charge_lose_target_factor × charge_distance`. Under
//! `chargeTrigger: enemySuppressed` (ADR 0032 §1) he also waits for fire superiority before he
//! starts: the fire on him has slackened and the enemy he would charge is a fresh sighting, down.
//!
//! Invariant: reads only the unit's own threat memory and morale, never an unseen enemy's live
//! position or any enemy's internal state. `charge_distance == 0` (the default) never proposes
//! anything, so pre-v5 doctrine is unchanged.

use super::{Decision, DecisionContext};
use crate::{
    definitions::{MELEE, TUNING},
    types::*,
    unit::Unit,
};

/// Under `enemySuppressed`, he starts a charge only while his own suppression is below this
/// (one near miss's worth, ADR 0032 §1, provisional).
pub(crate) const CHARGE_SUPPRESSION_MAX: f64 = 25.0;
/// An enemy showing less body than this (m) is down: prone, or ducked to prone height behind
/// cover (ADR 0032 §1, provisional; prone 0.45 m, kneeling 1.25 m).
pub(crate) const DOWN_BODY_HEIGHT_M: f64 = 0.6;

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
        // Shaken, pinned or tired soldiers do not start a charge (ADR 0014 §6, ADR 0015 §8).
        if let Some(m) = &me.morale {
            let dares = matches!(m.kind(), MoraleStateKind::Steady | MoraleStateKind::Wary);
            if !dares || m.exertion > MELEE.charge_max_start_exertion {
                return None;
            }
        }
        if me.doctrine.charge_trigger == ChargeTrigger::EnemySuppressed
            && !fire_superiority(me, ctx.input.tick)
        {
            return None;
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

/// Whether he sees fire superiority won (ADR 0032 §1): the fire on him has slackened, and the
/// nearest enemy he knows of is one he sees now (not a report or an old sighting) and who is down.
pub(crate) fn fire_superiority(me: &Unit, tick: u32) -> bool {
    let slackened = me
        .morale
        .as_ref()
        .is_none_or(|m| m.suppression < CHARGE_SUPPRESSION_MAX);
    let pos = me.nav.position;
    let nearest = me.perception.threats_slice().iter().min_by(|a, b| {
        a.position
            .distance(pos)
            .total_cmp(&b.position.distance(pos))
    });
    slackened
        && nearest.is_some_and(|t| {
            t.source == ContactSource::Seen
                && tick.saturating_sub(t.tick) <= TUNING.sight_far_refresh_ticks
                && t.body.body_height() < DOWN_BODY_HEIGHT_M
        })
}
