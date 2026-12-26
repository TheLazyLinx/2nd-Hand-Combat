//! Investigation proposal: moves to observe a remembered last-seen threat position within a
//! bounded search cost/radius, and marks unreachable memories investigated so units never stall.
//!
//! Invariant: a wide search (A* or the bounded Dijkstra) runs only when the decision input holds
//! one of this tick's investigation searches; otherwise the proposal defers, and a man already on
//! his way to look keeps going meanwhile.

use super::{scored_threats, Decision, DecisionContext, InvestigationSearch};
use crate::{map, navigation::SearchScratch, types::*, unit::Body};

pub(crate) enum InvestigateOutcome {
    Decision(Decision),
    Unreachable,
    /// He sees the remembered spot from where he stands: he has looked.
    Looked,
    None,
}

/// Claims this tick's wide search for the caller, or reports it deferred when none is held.
fn claim_search(ctx: &DecisionContext<'_>, search: &mut InvestigationSearch) -> bool {
    if ctx.input.investigation_search_allowed {
        *search = InvestigationSearch::Ran;
        true
    } else {
        *search = InvestigationSearch::Deferred;
        false
    }
}

/// Still on his way as `behavior`, he keeps going; otherwise nothing.
fn carry_on(ctx: &DecisionContext<'_>, behavior: Behavior) -> InvestigateOutcome {
    let me = ctx.input.unit;
    match me.nav.goal {
        Some(goal) if me.combat.behavior == behavior && me.en_route() => {
            InvestigateOutcome::Decision(Decision::move_to(
                behavior,
                goal,
                None,
                me.nav.patrol_index,
                None,
            ))
        }
        _ => InvestigateOutcome::None,
    }
}

pub(crate) fn propose(
    ctx: &DecisionContext<'_>,
    scratch: &mut SearchScratch,
    search: &mut InvestigationSearch,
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
            me.body(),
            memory.body,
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
        if !claim_search(ctx, search) {
            return carry_on(ctx, Behavior::Investigating);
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
    let spotting_range = me.standing_def.spotting_range;
    let target_pos = memory.position;
    let target_body = memory.body;
    let start_pos = me.nav.position;

    // Standing at `p` he would see the remembered spot.
    let observes = |p: Point| {
        p.distance(target_pos) <= spotting_range * target_body.conspicuity()
            && map::exposed_far_end_first_t(
                ctx.terrain,
                p,
                target_pos,
                Body::upright(me.standing_def),
                target_body,
                false,
            )
    };

    // He can observe the remembered spot from here, if need be by rising: nothing to investigate
    // within the post. His fire posture (`morale::posture`) keeps watch on it.
    if bounded && observes(start_pos) {
        return InvestigateOutcome::None;
    }
    let max_cost = if bounded {
        // A multiple of the straight-line time across the hold radius (its diameter).
        tactics.investigate_max_cost.min(
            crate::definitions::TUNING
                .search
                .investigate_hold_cost_multiple
                * 2.0
                * tactics.reposition_radius
                / me.def.speed.max(1e-6),
        )
    } else if tactics.reposition_sample_spacing > 0.0
        && ctx.preference == RoutePreference::Protected
    {
        tactics.investigate_max_cost.min(
            crate::definitions::TUNING
                .search
                .investigate_protected_max_cost,
        )
    } else {
        tactics.investigate_max_cost
    };
    let search_radius = if tactics.reposition_sample_spacing > 0.0
        && ctx.preference == RoutePreference::Protected
    {
        max_radius.min(
            crate::definitions::TUNING
                .search
                .investigate_protected_max_radius_m,
        )
    } else {
        max_radius
    };
    // On his way to a spot that will show him the place, to look or to fire: he sees it through.
    // A protected way to a firing position leads out of sight; were he to turn back for a look, he
    // would see the enemy, set out again, and never get there.
    let shows_him = |going: &InvestigateOutcome| {
        matches!(going, InvestigateOutcome::Decision(Decision { goal: Some(goal), .. })
            if within_hold(*goal) && observes(*goal))
    };
    let to_fire = carry_on(ctx, Behavior::Advancing);
    if shows_him(&to_fire) {
        return to_fire;
    }
    let on_his_way = carry_on(ctx, Behavior::Investigating);
    if shows_him(&on_his_way) {
        return on_his_way;
    }
    // Sent to look from where he stands, he would halt, and with a report every second never march on.
    if observes(start_pos) {
        return InvestigateOutcome::Looked;
    }
    if !claim_search(ctx, search) {
        return on_his_way;
    }
    // Cover hiding the remembered spot usually lies near it, so each candidate's sight line is
    // tested from that end first; the verdict is the same, found sooner.
    if let Some(goal) = scratch.run_dijkstra_first_matching_radius(
        ctx.terrain,
        &params,
        max_cost,
        search_radius,
        |p| p.distance(start_pos) <= max_radius && within_hold(p) && observes(p),
    ) {
        if goal.distance(start_pos) < crate::definitions::TUNING.advance_arrive_distance {
            return InvestigateOutcome::Looked;
        }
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
