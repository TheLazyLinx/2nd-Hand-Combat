//! Translates delivered Officer Mode orders into `Decision` proposals before `morale::gate`
//! (ADR 0021 §4, §7).
//!
//! Invariants:
//! - All proposals still pass through `morale::gate(proposal, unit)` in `battle.rs`, so Pinned
//!   units refuse `MoveAdvance`/`AssaultCharge` while keeping `Hold` and `FallBackRally`.
//! - `Shaken` units hesitate `SHAKEN_ORDER_HESITATION_SECONDS` (2 s) on non-self orders and
//!   refuse `AssaultCharge`.
//! - Never teleports units, skips pathfinding, or reads unseen enemies.

use super::transport::SHAKEN_ORDER_HESITATION_SECONDS;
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
    pub resolved_point: Option<Point>,
}

/// Proposes a tactical `Decision` from an active order, or returns `None` when the unit should
/// fall through to formation slot tracking / normal doctrine (e.g. formation follower during
/// leader advance, or Shaken unit still hesitating).
pub(crate) fn propose(
    ctx: &DecisionContext<'_>,
    order: OrderDirective,
    scratch: &mut SearchScratch,
) -> Option<Decision> {
    let me = ctx.input.unit;
    let morale_kind = me.morale.as_ref().map(|m| m.kind());

    // Shaken hesitation on non-self squad/voice orders (ADR 0021 §7).
    if !order.is_commander_self && morale_kind == Some(MoraleStateKind::Shaken) {
        let hesitation_ticks = (SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32;
        if ctx.input.tick < order.delivered_tick.saturating_add(hesitation_ticks) {
            return Some(idle_hold(ctx));
        }
    }

    match order.payload {
        OrderPayload::CommanderMove { destination, route } => {
            let goal = order.resolved_point.unwrap_or(destination);
            if me.nav.position.distance(goal) <= 0.6 {
                return Some(idle_hold(ctx));
            }
            Some(move_with_route(
                ctx,
                Behavior::Searching,
                goal,
                None,
                route,
                scratch,
            ))
        }
        OrderPayload::CommanderFollow { .. } => {
            let goal = order.resolved_point?;
            if me.nav.position.distance(goal) <= 1.2 {
                return Some(idle_hold(ctx));
            }
            Some(Decision::move_to(
                Behavior::Searching,
                goal,
                None,
                me.nav.patrol_index,
                None,
            ))
        }
        OrderPayload::MoveAdvance { destination, route } => {
            // Non-Loose formation followers defer to their leader's formation slots while advancing.
            if !order.is_group_leader && ctx.input.formation.is_some_and(|f| f.slot.is_some()) {
                return None;
            }
            let goal = order.resolved_point.unwrap_or(destination);
            let arrive_tol = if order.is_group_leader { 1.2 } else { 2.0 };
            if me.nav.position.distance(goal) <= arrive_tol {
                return Some(idle_hold(ctx));
            }
            Some(move_with_route(
                ctx,
                Behavior::Advancing,
                goal,
                None,
                route,
                scratch,
            ))
        }
        OrderPayload::Hold { position } => {
            if let Some(target) = order.resolved_point.or(position) {
                if !order.is_group_leader && ctx.input.formation.is_some_and(|f| f.slot.is_some()) {
                    return None;
                }
                if me.nav.position.distance(target) > 1.5 {
                    let beh = if ctx.threat.is_some() {
                        Behavior::Advancing
                    } else {
                        Behavior::Searching
                    };
                    return Some(Decision::move_to(
                        beh,
                        target,
                        None,
                        me.nav.patrol_index,
                        None,
                    ));
                }
            }
            Some(idle_hold(ctx))
        }
        OrderPayload::AssaultCharge { target_point } => {
            // Shaken soldiers refuse AssaultCharge (ADR 0015 §8, ADR 0021 §7).
            if morale_kind == Some(MoraleStateKind::Shaken) {
                return Some(idle_hold(ctx));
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
            if me.nav.position.distance(target) <= 1.2 {
                return Some(idle_hold(ctx));
            }
            Some(Decision::move_to(
                Behavior::Charging,
                target,
                None,
                me.nav.patrol_index,
                None,
            ))
        }
        OrderPayload::FallBackRally { destination } => {
            let goal = order.resolved_point.unwrap_or(destination);
            if me.nav.position.distance(goal) <= 2.0 {
                return Some(idle_hold(ctx));
            }
            Some(move_with_route(
                ctx,
                Behavior::FallingBack,
                goal,
                Some(goal),
                Some(RoutePreference::Protected),
                scratch,
            ))
        }
        OrderPayload::FireOnBeatenZone { .. }
        | OrderPayload::SetFormation { .. }
        | OrderPayload::SetFireDiscipline { .. }
        | OrderPayload::CancelOrder => None,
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
