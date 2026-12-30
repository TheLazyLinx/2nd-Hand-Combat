//! Translates delivered Officer Mode / standing-plan orders into `Decision` proposals before
//! `morale::gate`, evaluating active disobedience (`BalkedCharge`, `UnauthorizedFallback`) from
//! local morale, wounds, suppression, and leader voice proximity (ADR 0021 §4/§7, ADR 0024 §4).
//!
//! Invariants:
//! - All proposals pass through `morale::gate(proposal, unit)` in `battle.rs`, except that a
//!   pinned soldier who settled to obey his order (`orders/pinned.rs`) skips the pin hold.
//! - `Shaken` units hesitate `SHAKEN_ORDER_HESITATION_SECONDS` (2 s) on non-self orders, balk at
//!   `AssaultCharge` (logging `BalkedCharge` when leaderless), and execute `UnauthorizedFallback`
//!   on `Hold` when leaderless and `LightlyWounded`.
//! - Never teleports units, skips pathfinding, or reads unseen enemies.

use super::{
    compliance,
    pinned::{self, PinnedResponse},
    transport::SHAKEN_ORDER_HESITATION_SECONDS,
};
use crate::{
    decisions::{Decision, DecisionContext},
    definitions::STEP,
    navigation::SearchScratch,
    types::*,
};

/// Read-only active order directive handed into `decisions::decide_with` for one unit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrderDirective {
    pub payload: OrderPayload,
    pub delivered_tick: u32,
    pub is_commander_self: bool,
    /// The player's officer has no order at all: he stands by at `resolved_point` (ADR 0021 §4).
    pub stands_by: bool,
    pub is_group_leader: bool,
    pub leader_in_voice: bool,
    /// Settled per-order verdict of a pinned soldier (`orders/pinned.rs`); `None` until settled.
    pub pinned_obeys: Option<bool>,
    pub resolved_point: Option<Point>,
}

/// Proposal output from an order directive, optionally flagging an active disobedience event.
pub(crate) struct OrderProposal {
    pub decision: Option<Decision>,
    pub disobedience: Option<ComplianceEventKind>,
}

/// Proposes a tactical `Decision` from an active order, or returns `decision: None` when the unit
/// should fall through to formation slot tracking / normal doctrine.
pub(crate) fn propose(
    ctx: &DecisionContext<'_>,
    order: OrderDirective,
    scratch: &mut SearchScratch,
) -> OrderProposal {
    let me = ctx.input.unit;
    let morale_kind = me.morale.as_ref().map(|m| m.kind());

    // Shaken hesitation on non-self squad/voice orders (ADR 0021 §7), except active disobedience
    // checks (`BalkedCharge` / `UnauthorizedFallback`) which resolve immediately below.
    let hesitating = !order.is_commander_self
        && morale_kind == Some(MoraleStateKind::Shaken)
        && !matches!(
            order.payload,
            OrderPayload::AssaultCharge { .. } | OrderPayload::Hold { .. }
        )
        && ctx.input.tick
            < order
                .delivered_tick
                .saturating_add((SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32);
    if hesitating {
        return OrderProposal {
            decision: Some(idle_hold(ctx)),
            disobedience: None,
        };
    }
    // A pinned soldier who loses his per-order roll never leaves cover, and crawls to cover when
    // caught in the open; one who wins it obeys below (ADR 0024 §4, 2026-12-05 amendment).
    if !order.is_commander_self {
        match pinned::response(
            me,
            order.payload,
            ctx.threat,
            ctx.terrain,
            order.pinned_obeys,
        ) {
            Some(PinnedResponse::CrawlToCover) => {
                let decision = crate::decisions::fallback::propose_forced(ctx, scratch)
                    .unwrap_or_else(|| local_rear_fallback(ctx));
                return OrderProposal {
                    decision: Some(decision),
                    disobedience: Some(ComplianceEventKind::UnauthorizedFallback),
                };
            }
            Some(PinnedResponse::Refuse(kind)) => {
                return OrderProposal {
                    decision: Some(idle_hold(ctx)),
                    disobedience: Some(kind),
                };
            }
            Some(PinnedResponse::Obey) | None => {}
        }
    }

    match order.payload {
        OrderPayload::CommanderMove { destination, route } => {
            let goal = order.resolved_point.unwrap_or(destination);
            let decision = if me.nav.position.distance(goal)
                <= crate::definitions::TUNING.orders.commander_arrive_m
            {
                idle_hold(ctx)
            } else {
                move_with_route(ctx, Behavior::Searching, goal, None, route)
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::CommanderFollow { .. } => {
            let Some(goal) = order.resolved_point else {
                return OrderProposal {
                    decision: None,
                    disobedience: None,
                };
            };
            let decision = if me.nav.position.distance(goal)
                <= crate::definitions::TUNING.orders.follow_arrive_m
            {
                idle_hold(ctx)
            } else {
                Decision::move_to(Behavior::Searching, goal, None, me.nav.patrol_index, None)
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::MoveAdvance { destination, route } => {
            // Non-Loose formation followers defer to their leader's formation slots while advancing.
            if !order.is_group_leader && ctx.input.formation.is_some_and(|f| f.slot.is_some()) {
                return OrderProposal {
                    decision: None,
                    disobedience: None,
                };
            }
            let goal = order.resolved_point.unwrap_or(destination);
            let arrive_tol = if order.is_group_leader {
                crate::definitions::TUNING.orders.advance_leader_arrive_m
            } else {
                crate::definitions::TUNING.orders.advance_member_arrive_m
            };
            let decision = if me.nav.position.distance(goal) <= arrive_tol {
                idle_hold(ctx)
            } else {
                move_with_route(ctx, Behavior::Advancing, goal, None, route)
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::Hold { position } => {
            // Active disobedience: `UnauthorizedFallback` when Shaken + LightlyWounded + no
            // leader in attenuated voice range (ADR 0024 §4).
            if !order.is_commander_self
                && compliance::should_unauthorized_fallback(me, order.leader_in_voice)
            {
                let fallback_dec = crate::decisions::fallback::propose_forced(ctx, scratch)
                    .unwrap_or_else(|| local_rear_fallback(ctx));
                return OrderProposal {
                    decision: Some(fallback_dec),
                    disobedience: Some(ComplianceEventKind::UnauthorizedFallback),
                };
            }
            if !order.is_commander_self && morale_kind == Some(MoraleStateKind::Shaken) {
                let hesitation_ticks = (SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32;
                if ctx.input.tick < order.delivered_tick.saturating_add(hesitation_ticks) {
                    return OrderProposal {
                        decision: Some(idle_hold(ctx)),
                        disobedience: None,
                    };
                }
            }
            if let Some(target) = order.resolved_point.or(position) {
                if !order.is_group_leader && ctx.input.formation.is_some_and(|f| f.slot.is_some()) {
                    return OrderProposal {
                        decision: None,
                        disobedience: None,
                    };
                }
                if me.nav.position.distance(target)
                    > crate::definitions::TUNING.orders.hold_return_m
                {
                    let beh = if ctx.threat.is_some() {
                        Behavior::Advancing
                    } else {
                        Behavior::Searching
                    };
                    return OrderProposal {
                        decision: Some(Decision::move_to(
                            beh,
                            target,
                            None,
                            me.nav.patrol_index,
                            None,
                        )),
                        disobedience: None,
                    };
                }
            }
            OrderProposal {
                decision: Some(idle_hold(ctx)),
                disobedience: None,
            }
        }
        OrderPayload::AssaultCharge { target_point } => {
            // Shaken soldiers refuse AssaultCharge (ADR 0015 §8, ADR 0021 §7, ADR 0024 §4),
            // emitting `BalkedCharge` when leaderless (Pinned soldiers are handled above).
            let (refuses, active_balk) = compliance::charge_balk_event(me, order.leader_in_voice);
            if refuses {
                return OrderProposal {
                    decision: Some(idle_hold(ctx)),
                    disobedience: active_balk.then_some(ComplianceEventKind::BalkedCharge),
                };
            }
            let target = ctx
                .threats
                .iter()
                .filter(|t| {
                    t.position.distance(target_point)
                        <= crate::definitions::TUNING.orders.charge_target_near_point_m
                        || t.position.distance(me.nav.position)
                            <= crate::definitions::TUNING.orders.charge_target_near_self_m
                })
                .min_by(|a, b| {
                    a.position
                        .distance(me.nav.position)
                        .total_cmp(&b.position.distance(me.nav.position))
                })
                .map(|t| t.position)
                .unwrap_or_else(|| order.resolved_point.unwrap_or(target_point));
            let decision = if me.nav.position.distance(target)
                <= crate::definitions::TUNING.orders.charge_arrive_m
            {
                idle_hold(ctx)
            } else {
                Decision::move_to(Behavior::Charging, target, None, me.nav.patrol_index, None)
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::FallBackRally { destination } => {
            let goal = order.resolved_point.unwrap_or(destination);
            let decision = if me.nav.position.distance(goal)
                <= crate::definitions::TUNING.orders.rally_arrive_m
            {
                idle_hold(ctx)
            } else {
                move_with_route(
                    ctx,
                    Behavior::FallingBack,
                    goal,
                    Some(goal),
                    Some(RoutePreference::Protected),
                )
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::RequestFire { .. }
        | OrderPayload::FireOnBeatenZone { .. }
        | OrderPayload::SetFormation { .. }
        | OrderPayload::SetFireDiscipline { .. }
        | OrderPayload::OrientEmplaced { .. }
        | OrderPayload::RelocateEmplaced { .. }
        | OrderPayload::CancelOrder => OrderProposal {
            decision: None,
            disobedience: None,
        },
    }
}

fn idle_hold(ctx: &DecisionContext<'_>) -> Decision {
    let me = ctx.input.unit;
    let behavior =
        if ctx.input.visible_enemy.is_some_and(|e| {
            me.nav.position.distance(e.position) <= me.effective_engagement_distance()
        }) {
            Behavior::Engaging
        } else if ctx.threat.is_some() {
            Behavior::Defending
        } else {
            Behavior::Searching
        };
    Decision::hold(behavior, None, me.nav.patrol_index)
}

/// Rearward local retreat target when a suppressed/wounded soldier breaks a `Hold` order without
/// an explicit remembered enemy position.
fn local_rear_fallback(ctx: &DecisionContext<'_>) -> Decision {
    let me = ctx.input.unit;
    let dx = match ctx.patrol_direction {
        PatrolDirection::Forward => -crate::definitions::TUNING.orders.rear_fallback_offset_m,
        PatrolDirection::Reverse => crate::definitions::TUNING.orders.rear_fallback_offset_m,
    };
    let raw = Point {
        x: (me.nav.position.x + dx).clamp(1.0, (ctx.terrain.map.width as f64 - 1.0).max(1.0)),
        y: me.nav.position.y,
    };
    let goal = crate::formations::project_clear(ctx.terrain, raw);
    Decision::move_to(
        Behavior::FallingBack,
        goal,
        Some(goal),
        me.nav.patrol_index,
        None,
    )
}

/// A move to `goal` on the order's route preference. Movement plans and replans the route
/// (`Route::prepare_with`), so a preference other than doctrine is handed to it, not planned here.
fn move_with_route(
    ctx: &DecisionContext<'_>,
    behavior: Behavior,
    goal: Point,
    fallback_goal: Option<Point>,
    route_pref: Option<RoutePreference>,
) -> Decision {
    let me = ctx.input.unit;
    let mut decision = Decision::move_to(behavior, goal, fallback_goal, me.nav.patrol_index, None);
    decision.route_preference = route_pref.filter(|&p| p != me.doctrine.route_preference);
    decision
}
