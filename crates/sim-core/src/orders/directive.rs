//! Translates delivered Officer Mode / standing-plan orders into `Decision` proposals before
//! `morale::gate`, evaluating active disobedience (`BalkedCharge`, `UnauthorizedFallback`) from
//! local morale, wounds, suppression, and leader voice proximity (ADR 0021 §4/§7, ADR 0024 §4).
//!
//! Invariants:
//! - All proposals still pass through `morale::gate(proposal, unit)` in `battle.rs`.
//! - `Shaken` units hesitate `SHAKEN_ORDER_HESITATION_SECONDS` (2 s) on non-self orders, balk at
//!   `AssaultCharge`, and execute `UnauthorizedFallback` on `Hold` when leaderless and wounded or
//!   heavily suppressed (`>= 65`).
//! - Never teleports units, skips pathfinding, or reads unseen enemies.

use super::{compliance, transport::SHAKEN_ORDER_HESITATION_SECONDS};
use crate::{
    decisions::{Decision, DecisionContext},
    definitions::STEP,
    navigation::{Route, SearchParams, SearchScratch},
    types::*,
};

/// Read-only active order directive handed into `decisions::decide_with` for one unit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrderDirective {
    pub payload: OrderPayload,
    pub delivered_tick: u32,
    pub is_commander_self: bool,
    pub is_group_leader: bool,
    pub leader_in_voice: bool,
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

    match order.payload {
        OrderPayload::CommanderMove { destination, route } => {
            let goal = order.resolved_point.unwrap_or(destination);
            let decision = if me.nav.position.distance(goal) <= 0.6 {
                idle_hold(ctx)
            } else {
                move_with_route(ctx, Behavior::Searching, goal, None, route, scratch)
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
            let decision = if me.nav.position.distance(goal) <= 1.2 {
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
            let arrive_tol = if order.is_group_leader { 1.2 } else { 2.0 };
            let decision = if me.nav.position.distance(goal) <= arrive_tol {
                idle_hold(ctx)
            } else {
                move_with_route(ctx, Behavior::Advancing, goal, None, route, scratch)
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::Hold { position } => {
            // Active disobedience: `UnauthorizedFallback` when Shaken + (LightlyWounded or
            // suppression >= 65) + no leader in attenuated voice range (ADR 0024 §4).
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
                if me.nav.position.distance(target) > 1.5 {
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
            // emitting `BalkedCharge` when leaderless or under heavy suppression >= 45.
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
                    t.position.distance(target_point) <= 25.0
                        || t.position.distance(me.nav.position) <= 15.0
                })
                .min_by(|a, b| {
                    a.position
                        .distance(me.nav.position)
                        .total_cmp(&b.position.distance(me.nav.position))
                })
                .map(|t| t.position)
                .unwrap_or_else(|| order.resolved_point.unwrap_or(target_point));
            let decision = if me.nav.position.distance(target) <= 1.2 {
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
            let decision = if me.nav.position.distance(goal) <= 2.0 {
                idle_hold(ctx)
            } else {
                move_with_route(
                    ctx,
                    Behavior::FallingBack,
                    goal,
                    Some(goal),
                    Some(RoutePreference::Protected),
                    scratch,
                )
            };
            OrderProposal {
                decision: Some(decision),
                disobedience: None,
            }
        }
        OrderPayload::FireOnBeatenZone { .. }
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
        PatrolDirection::Forward => -12.0,
        PatrolDirection::Reverse => 12.0,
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

fn move_with_route(
    ctx: &DecisionContext<'_>,
    behavior: Behavior,
    goal: Point,
    fallback_goal: Option<Point>,
    route_pref: Option<RoutePreference>,
    scratch: &mut SearchScratch,
) -> Decision {
    let me = ctx.input.unit;
    let pref = route_pref.unwrap_or(me.doctrine.route_preference);
    let planned = if pref != me.doctrine.route_preference {
        let params = SearchParams {
            start: me.nav.position,
            unit_def: me.def,
            threats: ctx.threats,
            preference: pref,
            revealed: ctx.revealed,
            coarse_risk: pref == RoutePreference::Protected,
        };
        if pref == RoutePreference::Fastest {
            Route::direct_optimal_fastest_route(
                ctx.terrain,
                me.nav.position,
                goal,
                me.def.speed,
                ctx.threats,
                ctx.revealed,
            )
            .or_else(|| {
                scratch.run_astar(ctx.terrain, &params, goal);
                scratch
                    .cost(goal)
                    .map(|_| scratch.route_with_threats(ctx.terrain, goal, ctx.threats, pref))
            })
        } else {
            scratch.run_astar(ctx.terrain, &params, goal);
            scratch
                .cost(goal)
                .map(|_| scratch.route_with_threats(ctx.terrain, goal, ctx.threats, pref))
        }
    } else {
        None
    };
    Decision::move_to(behavior, goal, fallback_goal, me.nav.patrol_index, planned)
}
