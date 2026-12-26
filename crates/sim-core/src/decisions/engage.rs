//! Engagement approach proposal: closes distance toward a visible enemy beyond engagement range.

use super::{scored_threats, Decision, DecisionContext};
use crate::{definitions::TUNING, map, navigation::SearchScratch, types::*, unit::Body};

#[derive(Clone, Copy)]
struct ApproachCandidate {
    point: Point,
    cost: f64,
    offset: f64,
}

impl ApproachCandidate {
    fn is_better_than(&self, other: &Self) -> bool {
        let tol = TUNING.score_tolerance;
        self.cost < other.cost - tol
            || ((self.cost - other.cost).abs() <= tol && self.offset < other.offset)
    }
}

pub(crate) fn propose(ctx: &DecisionContext<'_>, scratch: &mut SearchScratch) -> Option<Decision> {
    let me = ctx.input.unit;
    let enemy = ctx.input.visible_enemy?;
    let engagement_distance = me.effective_engagement_distance();
    let distance = me.nav.position.distance(enemy.position);
    if distance <= engagement_distance {
        return None;
    }

    let ratio = (distance - engagement_distance) / distance;
    let desired = Point {
        x: me.nav.position.x + (enemy.position.x - me.nav.position.x) * ratio,
        y: me.nav.position.y + (enemy.position.y - me.nav.position.y) * ratio,
    };
    if map::travel_time_t(ctx.terrain, me.nav.position, desired, me.def.speed).is_some() {
        return Some(Decision::move_to(
            Behavior::Advancing,
            desired,
            None,
            me.nav.patrol_index,
            None,
        ));
    }

    // A `hold` unit cannot leave `reposition_radius` of its placement, so skip the firing-cell
    // scan and Dijkstra search when no point within the hold radius can be inside weapon range.
    if me.doctrine.mission == Mission::Hold
        && me.placement.position.distance(enemy.position)
            > engagement_distance + me.def.tactics.reposition_radius + 1e-9
    {
        return None;
    }

    // Lazily evaluate firing eligibility only on cells Dijkstra actually pops within
    // `engagement_distance` of the enemy, halting once all ties within `score_tolerance` of the
    // cheapest firing cell are settled (exact equivalent of scanning the full circle).
    let threats = scored_threats(ctx);
    let mut params = ctx.search_params();
    let max_cost = if me.def.tactics.reposition_sample_spacing > 0.0 {
        params.threats = &threats;
        params.coarse_risk = true;
        let search = &crate::definitions::TUNING.search;
        let risk_budget = if params.preference == RoutePreference::Protected {
            search.engage_protected_risk
        } else {
            1.0
        };
        let approach = (distance - engagement_distance).max(search.engage_min_approach_m);
        (approach * search.engage_cost_multiple) / me.def.speed.max(0.1) * risk_budget
    } else {
        f64::INFINITY
    };
    let matches = scratch.run_dijkstra_until_best_matching(
        ctx.terrain,
        &params,
        TUNING.score_tolerance,
        max_cost,
        |p| {
            p.distance(enemy.position) <= engagement_distance
                && map::exposed_t(
                    ctx.terrain,
                    p,
                    enemy.position,
                    Body::upright(me.standing_def),
                    enemy.body,
                    ctx.input.visible_enemy_revealed,
                )
        },
    );
    let mut best: Option<ApproachCandidate> = None;
    for (p, cost) in matches {
        let candidate = ApproachCandidate {
            point: p,
            cost,
            offset: p.distance(desired),
        };
        if best.as_ref().is_none_or(|b| candidate.is_better_than(b)) {
            best = Some(candidate);
        }
    }
    if let Some(chosen) = best {
        let route =
            scratch.route_with_threats(ctx.terrain, chosen.point, params.threats, ctx.preference);
        return Some(Decision::move_to(
            Behavior::Advancing,
            chosen.point,
            None,
            me.nav.patrol_index,
            Some(route),
        ));
    }

    Some(Decision::hold(
        Behavior::Engaging,
        None,
        me.nav.patrol_index,
    ))
}
