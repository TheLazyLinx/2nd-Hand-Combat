//! The decision stage of the fixed-step pipeline: staggered tactical decisions
//! behind the morale gate (ADR 0014), the protected routing-search budget, the wide
//! investigation-search budget, and the application of each decision to its soldier.
//!
//! Invariants: soldiers decide in unit-index order, and routing searches and deferred
//! investigation turns are granted round-robin from cursors that persist across ticks, so the
//! order here is part of every outcome. Only `decide` is called from the pipeline.

use super::Battle;
use crate::{
    decisions::{self, Decision, InvestigationSearch},
    definitions::{INVESTIGATION_SEARCHES_PER_TICK, ROUTING_SEARCHES_PER_TICK, TUNING},
    morale, schedule,
    types::*,
    unit::{ThreatInfo, Unit},
};

/// The wide investigation-search budget: at most `INVESTIGATION_SEARCHES_PER_TICK` per
/// tick. A soldier refused one waits, carrying on meanwhile; waiting soldiers take turns
/// round-robin from a persistent cursor, and the one whose turn it is decides that tick, so none
/// waits forever and nobody re-decides early just to ask again.
#[derive(Default)]
pub(super) struct InvestigationBudget {
    left: u32,
    /// The waiting soldier whose turn it is this tick; until he decides, nobody else searches.
    turn: Option<usize>,
    cursor: usize,
    /// Per unit: refused a wide search and waiting for a turn.
    waiting: Vec<bool>,
}

impl InvestigationBudget {
    fn start_tick(&mut self, units: &[Unit]) {
        let n = units.len();
        self.waiting.resize(n, false);
        // A soldier who broke or fell while waiting decides elsewhere, or never: he gives up his
        // turn so it does not hold up everyone else's searches.
        for (waiting, u) in self.waiting.iter_mut().zip(units) {
            *waiting &= u.can_act() && !u.is_broken();
        }
        self.left = INVESTIGATION_SEARCHES_PER_TICK;
        self.turn = None;
        let start = if n == 0 { 0 } else { self.cursor % n };
        for i in (0..n).map(|offset| (start + offset) % n) {
            if self.waiting[i] {
                self.turn = Some(i);
                self.cursor = (i + 1) % n;
                break;
            }
        }
    }

    fn allows(&self, i: usize) -> bool {
        self.left > 0 && self.turn.is_none_or(|turn| turn == i)
    }

    /// True when it is soldier `i`'s turn: he decides this tick even if not otherwise due.
    fn is_turn(&self, i: usize) -> bool {
        self.turn == Some(i)
    }

    fn record(&mut self, i: usize, search: InvestigationSearch) {
        if search == InvestigationSearch::Ran {
            self.left = self.left.saturating_sub(1);
        }
        self.waiting[i] = search == InvestigationSearch::Deferred;
        if self.turn == Some(i) {
            self.turn = None;
        }
    }
}

impl Battle {
    /// Tactical decisions behind the morale gate, then their application to each soldier.
    pub(super) fn decide(&mut self) {
        let n_units = self.units.len();
        self.scratch.routing.planned.clear();
        self.scratch.routing.planned.resize(n_units, false);
        self.scratch.routing.awaiting.clear();
        self.scratch.routing.awaiting.resize(n_units, false);
        self.scratch.routing.last_step_searches = 0;
        self.grant_routing_searches();
        self.scratch.investigation.start_tick(&self.units);
        self.send_helpers();
        self.scratch.compliance.clear();
        self.scratch.decisions.clear();
        for i in 0..n_units {
            let decision = self.decide_unit(i, self.scratch.routing.granted[i]);
            self.scratch.decisions.push(decision);
        }
        self.record_compliance();
        let decisions = self.scratch.decisions.drain(..);
        for (i, (u, decision)) in self.units.iter_mut().zip(decisions).enumerate() {
            if let Some(decision) = decision {
                apply_decision(
                    u,
                    decision,
                    self.scratch.routing.planned[i],
                    self.scratch.routing.awaiting[i],
                    self.tick,
                );
            }
        }
    }

    /// Protected routing searches left this tick (option I), granted with fair round-robin
    /// service across ticks.
    fn grant_routing_searches(&mut self) {
        let n_units = self.units.len();
        self.scratch.routing.granted.clear();
        self.scratch.routing.granted.resize(n_units, false);
        if n_units == 0 || ROUTING_SEARCHES_PER_TICK == 0 {
            return;
        }
        let mut remaining = ROUTING_SEARCHES_PER_TICK;
        let start = self.scratch.routing.cursor % n_units;
        for offset in 0..n_units {
            if remaining == 0 {
                break;
            }
            let i = (start + offset) % n_units;
            let u = &self.units[i];
            if !u.can_act()
                || !u.is_broken()
                || u.heeds_leader()
                || morale::keeps_routing_route(u, self.tick)
            {
                continue;
            }
            if schedule::first_decision_deferred(u.def.tactics, u.placement.id, self.tick) {
                continue;
            }
            self.scratch.routing.granted[i] = true;
            remaining -= 1;
            self.scratch.routing.cursor = (i + 1) % n_units;
        }
    }

    /// One soldier's decision this tick, or `None` when he is not due to decide. `granted` says
    /// whether he holds one of this tick's protected routing searches.
    fn decide_unit(&mut self, i: usize, granted: bool) -> Option<Decision> {
        let unit = &self.units[i];
        let tactics = unit.def.tactics;
        if schedule::first_decision_deferred(tactics, unit.placement.id, self.tick)
            && !self
                .orders
                .has_immediate_order(i, &self.units, &self.scenario)
        {
            return None;
        }
        let pos = unit.nav.position;
        let in_contact = self.pre_observations[i]
            .first()
            .is_some_and(|s| s.position.distance(pos) <= tactics.contact_radius);
        let interval = if in_contact {
            TUNING.decision_interval_ticks
        } else {
            tactics.quiet_decision_interval_ticks
        };
        let cadence_due = schedule::due(unit.placement.id, self.tick, interval);
        // A broken soldier without a current route (a stage reached, or stale) asks at once, and
        // a soldier whose wide-investigation turn has come decides now. One who heeds a leader
        // stops at once.
        let routing_due = unit.is_broken()
            && if unit.heeds_leader() {
                unit.nav.goal.is_some()
            } else {
                !morale::keeps_routing_route(unit, self.tick)
            };
        let investigation_turn = self.scratch.investigation.is_turn(i);
        let marches_on = self.formations.marches_on(i, &self.units, self.tick);
        if !unit.can_act()
            || (!cadence_due
                && !unit.needs_decision
                && !routing_due
                && !investigation_turn
                && !marches_on)
        {
            return None;
        }
        if unit.is_broken() {
            return self.decide_routing(i, granted);
        }
        let patrol_direction = self
            .scenario
            .faction(unit.placement.faction)
            .map(|f| f.patrol_direction)
            .unwrap_or_default();
        let visible_enemy = self.pre_observations[i].first().map(|s| ThreatInfo {
            position: s.position,
            body: s.body,
        });
        self.gather_fallback_allies(i);
        let unit = &self.units[i];
        let terrain = self.terrain.view(&self.scenario.map);
        let order = self
            .orders
            .directive(i, &self.units, &self.scenario, terrain);
        let delivered = order.as_ref().map(|o| o.delivered_tick);
        let commander_self = order.as_ref().is_some_and(|o| o.is_commander_self);
        let sent_back = commander_self
            || order
                .as_ref()
                .is_some_and(|o| matches!(o.payload, OrderPayload::FallBackRally { .. }));
        let mut outcome = decisions::decide_with_compliance(
            &decisions::DecisionInput {
                unit,
                visible_enemy,
                visible_enemy_revealed: self.pre_observations[i].first().is_some_and(|s| {
                    s.fresh && self.tick < self.units[s.index].combat.revealed_until
                }),
                visible_enemy_since: self.pre_observations[i]
                    .first()
                    .map_or(self.tick, |s| s.in_view_since),
                tick: self.tick,
                allies: &self.scratch.allies,
                formation: self
                    .formations
                    .directive(i, &self.units, order.is_some(), self.tick),
                order,
                mount: self.mounts.directive(i, &self.units, terrain),
                investigation_search_allowed: self.scratch.investigation.allows(i),
            },
            terrain,
            &mut self.scratch.search,
            &mut self.scratch.threats,
            patrol_direction,
        );
        if let Some(kind) = outcome.disobedience {
            self.scratch.compliance.push((i, kind));
        }
        self.scratch.investigation.record(i, outcome.investigation);
        if outcome.decision.behavior == Behavior::FallingBack
            && !sent_back
            && self.throws_before_leaving(i)
        {
            let (goal, patrol) = (
                outcome.decision.fallback_goal,
                outcome.decision.patrol_index,
            );
            outcome.decision = Decision::hold(Behavior::Engaging, goal, patrol);
        }
        outcome.decision = self.go_to_comrade(i, outcome.decision);
        // Morale decides whether this soldier complies (ADR 0014 §10), unless a pinned soldier
        // settled to obey his order (ADR 0024 §4).
        let decision = if outcome.pin_overridden {
            outcome.decision
        } else {
            morale::gate(outcome.decision, unit)
        };
        let decision = morale::stay_where_rallied(decision, unit, delivered);
        // A squad leader stays with his men while they are falling or pinned, unless the player
        // moves him himself (`formations::halt`).
        if commander_self {
            return Some(decision);
        }
        let enemy_in_range = visible_enemy.is_some_and(|e| {
            unit.nav.position.distance(e.position) <= unit.effective_engagement_distance()
        });
        Some(
            self.formations
                .halt_under_fire(i, &self.units, decision, enemy_in_range),
        )
    }

    /// A broken soldier's routing decision: a full protected plan when `granted` a search this
    /// tick, otherwise an interim fastest retreat or a hold pending a budgeted turn.
    fn decide_routing(&mut self, i: usize, granted: bool) -> Option<Decision> {
        let terrain = self.terrain.view(&self.scenario.map);
        let unit = &self.units[i];
        if unit.heeds_leader() {
            return Some(Decision::hold(
                Behavior::Routing,
                None,
                unit.nav.patrol_index,
            ));
        }
        if morale::keeps_routing_route(unit, self.tick) {
            return None;
        }
        let edge = self.morale.retreat_edge(unit.placement.faction);
        if !granted {
            // Wait for a budgeted search: keep any route still being followed, else run straight
            // back on a fastest route; if straight-back is blocked, hold pending a budgeted turn
            // without falling through into an uncapped search.
            if unit.combat.behavior == Behavior::Routing
                && unit
                    .nav
                    .goal
                    .is_some_and(|g| unit.nav.route.is_following(g))
            {
                return None;
            }
            if let Some(decision) = morale::interim_routing_decision(
                unit,
                edge,
                self.tick,
                terrain,
                &mut self.scratch.search,
            ) {
                return Some(decision);
            }
            self.scratch.routing.awaiting[i] = true;
            return Some(Decision::hold(
                Behavior::Routing,
                None,
                unit.nav.patrol_index,
            ));
        }
        self.scratch.routing.planned[i] = true;
        self.scratch.routing.last_step_searches += 1;
        Some(morale::routing_decision(
            unit,
            edge,
            self.tick,
            terrain,
            &mut self.scratch.search,
            &mut self.scratch.threats,
        ))
    }

    /// Fills `scratch.allies` with the friendly positions a withdrawing soldier falls back on, in
    /// unit-index order; leaves it empty for anyone else.
    fn gather_fallback_allies(&mut self, i: usize) {
        self.scratch.allies.clear();
        let unit = &self.units[i];
        if !unit.withdrawing() {
            return;
        }
        self.scratch.allies_found.clear();
        let my_pos = unit.nav.position;
        let my_faction = unit.placement.faction;
        let my_id = unit.placement.id;
        let radius = unit.def.tactics.fallback_radius;
        self.spatial
            .query_ally_radius(my_pos, radius, my_faction, |entry| {
                if entry.id != my_id
                    && !is_hostile(entry.faction, my_faction)
                    && my_pos.distance(entry.position) <= radius
                {
                    self.scratch
                        .allies_found
                        .push((entry.index(), entry.position));
                }
            });
        self.scratch.allies_found.sort_by_key(|&(idx, _)| idx);
        self.scratch
            .allies
            .extend(self.scratch.allies_found.iter().map(|&(_, p)| p));
    }
}

/// Writes one soldier's decision into his navigation and morale state. `planned` and `awaiting`
/// are his routing-search outcome this tick.
fn apply_decision(u: &mut Unit, decision: Decision, planned: bool, awaiting: bool, tick: u32) {
    let fallback = decision.fallback_goal;
    let old_fallback = u.nav.fallback_goal;
    u.combat.behavior = decision.behavior;
    if let Some(m) = u.morale.as_mut() {
        if u.combat.behavior == Behavior::Routing {
            if planned {
                m.routing_planned_tick = Some(tick);
                m.awaiting_routing_search = false;
            } else {
                m.awaiting_routing_search = awaiting;
            }
        } else {
            m.awaiting_routing_search = false;
        }
    }
    u.nav.goal = decision.goal;
    u.nav.fallback_goal = fallback;
    u.nav.patrol_index = decision.patrol_index;
    u.nav.route_preference = decision.route_preference;
    if let Some(route) = decision.route {
        u.nav.route = route;
    }
    if decision.mark_investigated {
        u.perception.mark_primary_unreachable();
    }
    if decision.looked {
        u.perception.mark_primary_investigated();
    }
    // A soldier waiting for this tick's search budget (interim fastest retreat or held on a
    // blocked straight-back edge) keeps asking; a full plan holds until replan.
    u.needs_decision =
        u.combat.behavior == Behavior::Routing && ((u.nav.goal.is_some() && !planned) || awaiting);
    u.nav.fallback_threat = if fallback.is_some() && fallback == old_fallback {
        u.nav.fallback_threat
    } else if fallback.is_some() {
        u.perception.primary().map(|m| m.position)
    } else {
        None
    };
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
