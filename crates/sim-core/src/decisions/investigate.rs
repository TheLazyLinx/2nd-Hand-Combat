//! Investigation proposal: moves to observe a remembered last-seen threat position within a
//! bounded search cost/radius, and marks unreachable memories investigated so units never stall.

use super::{Decision, DecisionContext};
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

    let params = ctx.search_params();
    if map::clear_t(
        ctx.terrain,
        me.nav.position,
        memory.position,
        me.def,
        memory.def,
    ) {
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
                ctx.threats,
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

    if let Some(goal) = scratch.run_dijkstra_first_matching(
        ctx.terrain,
        &params,
        me.def.tactics.investigate_max_cost,
        |p| {
            p.distance(target_pos) <= spotting_range * target_def.conspicuity
                && p.distance(start_pos) <= max_radius
                && map::exposure_t(ctx.terrain, p, target_pos, me.def, target_def, false) > 0.0
        },
    ) {
        let route = scratch.route_with_threats(ctx.terrain, goal, ctx.threats, ctx.preference);
        return InvestigateOutcome::Decision(Decision::move_to(
            Behavior::Investigating,
            goal,
            None,
            me.nav.patrol_index,
            Some(route),
        ));
    }

    if scratch.cost(target_pos).is_some() {
        let route =
            scratch.route_with_threats(ctx.terrain, target_pos, ctx.threats, ctx.preference);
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
