//! Investigation proposal: moves to observe a remembered last-seen threat position within a
//! bounded search cost/radius, and marks unreachable memories investigated so units never stall.

use super::{scored_threats, Decision, DecisionContext};
use crate::{map, navigation::SearchScratch, types::*};

pub(crate) enum InvestigateOutcome {
    Decision(Decision),
    Unreachable,
    None,
}

pub(crate) fn propose(
    ctx: &DecisionContext<'_>,
    scratch: &mut SearchScratch,
) -> InvestigateOutcome {
    let me = ctx.input.unit;
    let Some(memory) = me.perception.primary() else {
        return InvestigateOutcome::None;
    };
    if memory.investigated {
        return InvestigateOutcome::None;
    }

    let threats = scored_threats(ctx);
    let mut params = ctx.search_params();
    if me.def.tactics.reposition_sample_spacing > 0.0 {
        params.threats = &threats;
        params.coarse_risk = true;
    }
    // Option W: a `hold` soldier only looks within its hold radius (the mission filter would
    // discard anything farther), with the search cost capped to match.
    let tactics = me.def.tactics;
    let bounded = tactics.investigate_within_hold_radius && me.doctrine.mission == Mission::Hold;
    let anchor = me.placement.position;
    let within_hold = |p: Point| !bounded || p.distance(anchor) <= tactics.reposition_radius + 1e-9;
    if within_hold(memory.position)
        && map::clear_t(
            ctx.terrain,
            me.nav.position,
            memory.position,
            me.def,
            memory.def,
        )
    {
        if map::travel_time_t(ctx.terrain, me.nav.position, memory.position, me.def.speed).is_some()
        {
            return InvestigateOutcome::Decision(Decision::move_to(
                Behavior::Investigating,
                memory.position,
                None,
                me.nav.patrol_index,
                None,
            ));
        }
        scratch.run_astar(ctx.terrain, &params, memory.position);
        if scratch.cost(memory.position).is_some() {
            let route = scratch.route_with_threats(
                ctx.terrain,
                memory.position,
                params.threats,
                ctx.preference,
            );
            return InvestigateOutcome::Decision(Decision::move_to(
                Behavior::Investigating,
                memory.position,
                None,
                me.nav.patrol_index,
                Some(route),
            ));
        }
        return InvestigateOutcome::Unreachable;
    }

    let max_radius = me.def.tactics.investigate_max_radius;
    let spotting_range = me.def.spotting_range;
    let target_pos = memory.position;
    let target_def = memory.def;
    let start_pos = me.nav.position;

    // Already observing the remembered spot from here: nothing to investigate within the post.
    if bounded
        && start_pos.distance(target_pos) <= spotting_range * target_def.conspicuity
        && map::exposure_t(
            ctx.terrain,
            start_pos,
            target_pos,
            me.def,
            target_def,
            false,
        ) > 0.0
    {
        return InvestigateOutcome::None;
    }
    let max_cost = if bounded {
        // Three times the straight-line time across the hold radius.
        tactics
            .investigate_max_cost
            .min(3.0 * 2.0 * tactics.reposition_radius / me.def.speed.max(1e-6))
    } else if tactics.reposition_sample_spacing > 0.0
        && ctx.preference == RoutePreference::Protected
    {
        tactics.investigate_max_cost.min(30.0)
    } else {
        tactics.investigate_max_cost
    };
    let search_radius = if tactics.reposition_sample_spacing > 0.0
        && ctx.preference == RoutePreference::Protected
    {
        max_radius.min(28.0)
    } else {
        max_radius
    };
    if let Some(goal) = scratch.run_dijkstra_first_matching_radius(
        ctx.terrain,
        &params,
        max_cost,
        search_radius,
        |p| {
            p.distance(target_pos) <= spotting_range * target_def.conspicuity
                && p.distance(start_pos) <= max_radius
                && within_hold(p)
                && map::exposure_t(ctx.terrain, p, target_pos, me.def, target_def, false) > 0.0
        },
    ) {
        let route = scratch.route_with_threats(ctx.terrain, goal, params.threats, ctx.preference);
        return InvestigateOutcome::Decision(Decision::move_to(
            Behavior::Investigating,
            goal,
            None,
            me.nav.patrol_index,
            Some(route),
        ));
    }

    if !bounded && scratch.cost(target_pos).is_some() {
        let route =
            scratch.route_with_threats(ctx.terrain, target_pos, params.threats, ctx.preference);
        return InvestigateOutcome::Decision(Decision::move_to(
            Behavior::Investigating,
            target_pos,
            None,
            me.nav.patrol_index,
            Some(route),
        ));
    }

    InvestigateOutcome::Unreachable
}
