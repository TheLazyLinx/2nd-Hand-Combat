//! Morale gate between doctrine proposals and execution (ADR 0014 §10), plus the routing
//! intention for Broken units.
//!
//! Doctrine (and, later, a command channel) proposes a `Decision`; `gate` decides whether this
//! soldier will comply given its morale state. Pure functions of immutable unit state and
//! terrain: no RNG, no world mutation.

use super::{system::Edge, Band};
use crate::{
    decisions::Decision,
    definitions::{
        ROUTING_REPLAN_SECONDS, ROUTING_REPLAN_STAGGER_SECONDS, ROUTING_STAGE_COST_FACTOR,
        ROUTING_STAGE_METRES, ROUTING_THREAT_LIMIT, STEP,
    },
    navigation::{SearchParams, SearchScratch},
    terrain::Terrain,
    types::*,
    unit::{ThreatInfo, Unit},
};

/// Applies morale effects to a doctrine proposal. Returns `decision` unchanged for units
/// without morale and for Steady/Shaken units.
pub(crate) fn gate(decision: Decision, unit: &Unit) -> Decision {
    let Some(m) = &unit.morale else {
        return decision;
    };
    if m.kind() != MoraleStateKind::Pinned {
        return decision;
    }
    let radius = m.spec.pinned_move_radius;
    match decision.behavior {
        // Withdrawal stays allowed (crawling away at prone speed).
        Behavior::FallingBack => decision,
        Behavior::Engaging | Behavior::Defending => match decision.goal {
            Some(goal) if goal.distance(unit.nav.position) > radius => Decision::hold(
                Behavior::Pinned,
                decision.fallback_goal,
                decision.patrol_index,
            ),
            _ => Decision {
                behavior: Behavior::Pinned,
                ..decision
            },
        },
        _ => Decision::hold(
            Behavior::Pinned,
            decision.fallback_goal,
            decision.patrol_index,
        ),
    }
}

/// He rallied and is still Shaken, so he does not go anywhere by himself.
pub(crate) fn stays_where_rallied(unit: &Unit) -> bool {
    (unit.morale.as_ref()).is_some_and(|m| m.band == Band::Shaken && m.rallied.is_some())
}

/// A man who rallied stays where he was steadied, and fights from there, for as long as he is
/// Shaken: he does not go forward again by himself or on an order he had before he ran. A new
/// order (`delivered` after he rallied) moves him.
pub(crate) fn stay_where_rallied(
    decision: Decision,
    unit: &Unit,
    delivered: Option<u32>,
) -> Decision {
    let stays = unit.morale.as_ref().is_some_and(|m| {
        m.band == Band::Shaken
            && m.rallied
                .is_some_and(|r| delivered.is_none_or(|tick| tick <= r.tick))
    });
    let behavior = match decision.behavior {
        Behavior::Advancing | Behavior::Investigating => Behavior::Defending,
        Behavior::Searching => Behavior::Searching,
        _ => return decision,
    };
    if !stays || decision.goal.is_none() {
        return decision;
    }
    Decision::hold(behavior, decision.fallback_goal, decision.patrol_index)
}

/// Fills `buf` with the threats a routing soldier weighs: its remembered threats, nearest
/// `ROUTING_THREAT_LIMIT` first (ties keep memory order, which is by enemy ID).
pub(crate) fn routing_threats(unit: &Unit, buf: &mut Vec<ThreatInfo>) {
    unit.perception.fill_threats(buf);
    if buf.len() > ROUTING_THREAT_LIMIT {
        let pos = unit.nav.position;
        buf.sort_by(|a, b| {
            a.position
                .distance(pos)
                .total_cmp(&b.position.distance(pos))
        });
        buf.truncate(ROUTING_THREAT_LIMIT);
    }
}

/// A routing soldier still following a route planned within `ROUTING_REPLAN_SECONDS` (plus its
/// ID-spread stagger) keeps it instead of searching again.
pub(crate) fn keeps_routing_route(unit: &Unit, tick: u32) -> bool {
    let Some(goal) = unit.nav.goal else {
        return false;
    };
    let replan = (ROUTING_REPLAN_SECONDS / STEP).round() as u32
        + super::id_spread(
            unit.placement.id,
            (ROUTING_REPLAN_STAGGER_SECONDS / STEP).round() as u32,
        );
    unit.combat.behavior == Behavior::Routing
        && unit.nav.route.is_following(goal)
        && !unit.nav.route.is_stale()
        && unit
            .morale
            .as_ref()
            .and_then(|m| m.routing_planned_tick)
            .is_some_and(|planned| tick.saturating_sub(planned) < replan)
}

/// Interim retreat while this tick's protected routing searches are spent (option I): a fastest
/// route straight back to the retreat edge. `None` when that point is unreachable.
pub(crate) fn interim_routing_decision(
    unit: &Unit,
    edge: Edge,
    tick: u32,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
) -> Option<Decision> {
    let flee = unit
        .morale
        .as_ref()
        .map_or(1.0, |m| m.spec.flee_edge_distance);
    let goal = edge.point_behind(terrain.map, unit.nav.position, 0.5 * flee);
    let revealed = tick < unit.combat.revealed_until;
    if let Some(route) = crate::navigation::Route::direct_optimal_fastest_route(
        terrain,
        unit.nav.position,
        goal,
        unit.def.speed,
        &[],
        revealed,
    ) {
        return Some(Decision::move_to(
            Behavior::Routing,
            goal,
            None,
            unit.nav.patrol_index,
            Some(route),
        ));
    }
    let params = SearchParams {
        start: unit.nav.position,
        unit_def: unit.def,
        threats: &[],
        preference: RoutePreference::Fastest,
        revealed,
        coarse_risk: false,
    };
    scratch.run_astar(terrain, &params, goal);
    scratch.cost(goal)?;
    let route = scratch.route_with_threats(terrain, goal, &[], RoutePreference::Fastest);
    Some(Decision::move_to(
        Behavior::Routing,
        goal,
        None,
        unit.nav.patrol_index,
        Some(route),
    ))
}

/// Routing intention for a Broken unit: the next retreat stage (option U), ending at the nearest
/// reachable point within `flee_edge_distance` of its faction's retreat edge, on a `Protected` route against remembered threats. Holds in
/// place (still `Routing`) when no route exists, which the surrender check treats as cornered.
pub(crate) fn routing_decision(
    unit: &Unit,
    edge: Edge,
    tick: u32,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats_buf: &mut Vec<ThreatInfo>,
) -> Decision {
    let flee = unit
        .morale
        .as_ref()
        .map_or(1.0, |m| m.spec.flee_edge_distance);
    routing_threats(unit, threats_buf);
    let params = SearchParams {
        start: unit.nav.position,
        unit_def: unit.def,
        threats: threats_buf.as_slice(),
        preference: RoutePreference::Protected,
        revealed: tick < unit.combat.revealed_until,
        coarse_risk: true,
    };
    let map = terrain.map;
    // Option U: plan one stage, the cheapest protected cell at least `ROUTING_STAGE_METRES`
    // nearer the edge (or the edge itself); the next stage is planned on arrival.
    let target = flee.max(edge.distance(map, unit.nav.position) - ROUTING_STAGE_METRES);
    // Option V: cap the stage search; without a protected stage in reach, run straight back.
    let cap = ROUTING_STAGE_COST_FACTOR * ROUTING_STAGE_METRES / unit.def.speed.max(1e-6);
    let goal = scratch
        .run_dijkstra_first_matching(terrain, &params, cap, |p| edge.distance(map, p) <= target);
    if goal.is_none() {
        if let Some(decision) = interim_routing_decision(unit, edge, tick, terrain, scratch) {
            return decision;
        }
        // Neither: run an uncapped Fastest (zero-exposure) search so a reachable escape around
        // obstacles is never missed for the cornered check without expanding the full map with
        // protected raycasts.
        let fast_params = SearchParams {
            start: unit.nav.position,
            unit_def: unit.def,
            threats: &[],
            preference: RoutePreference::Fastest,
            revealed: tick < unit.combat.revealed_until,
            coarse_risk: false,
        };
        if let Some(escape) =
            scratch.run_dijkstra_first_matching(terrain, &fast_params, f64::INFINITY, |p| {
                edge.distance(map, p) <= target
            })
        {
            let route = scratch.route_with_threats(terrain, escape, &[], RoutePreference::Fastest);
            return Decision::move_to(
                Behavior::Routing,
                escape,
                None,
                unit.nav.patrol_index,
                Some(route),
            );
        }
    }
    match goal {
        Some(goal) => {
            let route = scratch.route_with_threats(
                terrain,
                goal,
                threats_buf.as_slice(),
                RoutePreference::Protected,
            );
            Decision::move_to(
                Behavior::Routing,
                goal,
                None,
                unit.nav.patrol_index,
                Some(route),
            )
        }
        None => Decision::hold(Behavior::Routing, None, unit.nav.patrol_index),
    }
}
