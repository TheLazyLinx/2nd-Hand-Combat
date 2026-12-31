//! Officer Mode v1/v2 & standing-plan command system: physical commander movement, experience-
//! scaled command capacity, stacked multi-step order queues, perceived-state Plan B/C
//! contingencies, active disobedience compliance logging, delayed Commander POV reports, and
//! automatic 2IC handover (ADR 0021 Part B, ADR 0024). Plans can wait on another squad's
//! completed step, learnt with the report delay (`coordination.rs`, checked in
//! `coordination_checks.rs`; ADR 0024 §2a).
//!
//! Invariants:
//! - When `scenario.officer_mode` is `None` AND no group defines `standing_plan`, `OrderSystem`
//!   stays inactive with zero per-tick cost and zero RNG.
//! - Live orders (including `OrderPlan` queues and contingencies) are stamped with `issued_tick`
//!   in `order_log` so `(scenario, seed, order_log)` reproduces bit-for-bit (Decision E12).
//! - Delivered orders feed into `decisions::decide_with` BEFORE `morale::gate` so morale,
//!   suppression, and active disobedience govern compliance organically.

pub(crate) mod compliance;
mod contact_reports;
mod contingency;
mod coordination;
mod coordination_checks;
mod cut_waits;
mod deliver;
mod directive;
mod dispatch;
mod experience;
mod friendly;
mod friendly_scene;
#[cfg(feature = "ts-export")]
pub(crate) use experience::{
    CONTINGENCY_LABEL_MAX, ENGINE_MAX_CONTINGENCIES, ENGINE_MAX_CONTINGENCY_STEPS,
    ENGINE_MAX_PLAN_STEPS,
};
mod hierarchy;
mod intel;
mod known_orders;
mod overtaken;
mod pinned;
mod places;
mod plans;
mod queue;
mod recipients;
mod squad_nerve;
mod transport;
pub(crate) mod validation;
mod view;
mod waiting;

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod coordination_tests;
#[cfg(test)]
mod coordination_validation_tests;
#[cfg(test)]
mod friendly_tests;
#[cfg(test)]
mod nerve_tests;
#[cfg(test)]
mod overtaken_tests;
#[cfg(test)]
mod own_squad_tests;
#[cfg(test)]
mod pinned_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod recipients_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod subgroup_tests;
#[cfg(test)]
mod succession_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod v2_tests;

#[cfg(feature = "ts-export")]
pub(crate) use contact_reports::COMMANDER_REPORT_RETENTION_SECONDS;
pub(crate) use cut_waits::cut_waits_on_the_missing;
pub(crate) use directive::{propose as propose_order_decision, OrderDirective};
pub(crate) use friendly::FriendlyReports;
pub(crate) use hierarchy::validate_officer_mode;
pub(crate) use intel::CommanderIntel;
pub(crate) use pinned::lifts_pin as order_lifts_pin;
pub(crate) use queue::OrderSubjects;
pub(crate) use validation::validate_standing_plans;

use crate::{
    definitions::STEP, objectives::ObjectiveSystem, perception::Sighting, terrain::Terrain,
    types::*, unit::Unit,
};
use compliance::EventLog;
use queue::GroupPlanRuntime;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
enum CommanderSelfState {
    None,
    Move {
        destination: Point,
        route: Option<RoutePreference>,
        delivered_tick: u32,
    },
    Follow {
        group_id: u32,
        distance_m: f64,
        delivered_tick: u32,
        target_point: Option<Point>,
    },
    Hold {
        position: Option<Point>,
        delivered_tick: u32,
    },
}

#[derive(Clone, Debug)]
struct InTransitOrder {
    order: CommandOrder,
    deliver_tick: u32,
    transport: OrderTransport,
    origin: Point,
    destination: Point,
    voice_recipients: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct UnitOrderOverride {
    payload: OrderPayload,
    delivered_tick: u32,
}

pub(crate) struct OrderSystem {
    config: Option<OfficerModeConfig>,
    active_commander_id: Option<u32>,
    commander_experience: OfficerExperience,
    handover_disruption_until: u32,
    next_seq: u32,
    order_log: Vec<CommandOrder>,
    queued: Vec<CommandOrder>,
    in_transit: Vec<InTransitOrder>,
    /// Orders carried out ahead of an older one still in transit.
    applied: overtaken::AppliedOrders,
    commander_self: CommanderSelfState,
    /// Where the commander stands by while he has no order (`note_commander_post`).
    commander_post: Option<Point>,
    group_orders: Vec<GroupPlanRuntime>,
    pending_standing_plans: Vec<(u32, OrderPlan)>,
    unit_overrides: Vec<Option<UnitOrderOverride>>,
    /// One settled obey/disobey verdict per pinned soldier and delivered order (ADR 0024 §4).
    pinned_verdicts: Vec<Option<pinned::PinnedVerdict>>,
    events: EventLog,
    intel: CommanderIntel,
    nerve: squad_nerve::SquadNerve,
}

impl OrderSystem {
    pub(crate) fn new(scenario: &Scenario, units: &[Unit]) -> Self {
        let mut pending_standing_plans: Vec<(u32, OrderPlan)> = scenario
            .groups
            .iter()
            .filter_map(|g| g.standing_plan.clone().map(|p| (g.id, p)))
            .collect();
        pending_standing_plans.sort_by_key(|(gid, _)| *gid);
        let Some(cfg) = scenario.officer_mode.clone() else {
            return Self {
                config: None,
                active_commander_id: None,
                commander_experience: OfficerExperience::default(),
                handover_disruption_until: 0,
                next_seq: 1,
                order_log: Vec::new(),
                queued: Vec::new(),
                in_transit: Vec::new(),
                applied: overtaken::AppliedOrders::default(),
                commander_self: CommanderSelfState::None,
                commander_post: None,
                group_orders: Vec::new(),
                pending_standing_plans,
                unit_overrides: Vec::new(),
                pinned_verdicts: vec![None; units.len()],
                events: EventLog::default(),
                intel: CommanderIntel::default(),
                nerve: Default::default(),
            };
        };
        let active_commander_id = hierarchy::pick_initial_commander(scenario, units, &cfg);
        let commander_experience = experience::initial_experience(units, active_commander_id);
        let intel = CommanderIntel::new(scenario, units, cfg.player_faction);
        let nerve = squad_nerve::SquadNerve::new(scenario, units, cfg.player_faction);
        Self {
            config: Some(cfg),
            active_commander_id,
            commander_experience,
            handover_disruption_until: 0,
            next_seq: 1,
            order_log: Vec::new(),
            queued: Vec::new(),
            in_transit: Vec::new(),
            applied: overtaken::AppliedOrders::default(),
            commander_self: CommanderSelfState::None,
            commander_post: None,
            group_orders: Vec::new(),
            pending_standing_plans,
            unit_overrides: vec![None; units.len()],
            pinned_verdicts: vec![None; units.len()],
            events: EventLog::default(),
            intel,
            nerve,
        }
    }

    #[inline]
    pub(crate) fn enabled(&self) -> bool {
        self.config.is_some()
    }

    #[inline]
    pub(crate) fn has_any_orders(&self) -> bool {
        self.config.is_some()
            || !self.group_orders.is_empty()
            || !self.pending_standing_plans.is_empty()
    }

    #[inline]
    pub(crate) fn config(&self) -> Option<&OfficerModeConfig> {
        self.config.as_ref()
    }

    #[inline]
    pub(crate) fn active_commander_id(&self) -> Option<u32> {
        self.active_commander_id
    }

    #[inline]
    pub(crate) fn order_log(&self) -> &[CommandOrder] {
        &self.order_log
    }

    #[inline]
    pub(crate) fn intel(&self) -> Option<&CommanderIntel> {
        self.enabled().then_some(&self.intel)
    }

    pub(crate) fn recent_compliance(&self) -> &[ComplianceEvent] {
        self.events.compliance()
    }

    pub(crate) fn recent_contingencies(&self) -> &[ContingencyEvent] {
        self.events.contingencies()
    }

    pub(crate) fn recent_step_reports(&self) -> &[StepReport] {
        self.events.step_reports()
    }

    pub(crate) fn active_direct_groups(&self, scenario: &Scenario) -> u32 {
        let Some(player_faction) = self.config.as_ref().map(|c| c.player_faction) else {
            return 0;
        };
        let mut active: HashSet<u32> = HashSet::new();
        for g in &self.group_orders {
            if !g.cancelled
                && (g.maneuver.is_some() || g.beaten_zone.is_some() || !g.steps.is_empty())
                && scenario
                    .group(g.group_id)
                    .is_some_and(|def| def.faction == player_faction)
            {
                active.insert(g.group_id);
            }
        }
        for t in &self.in_transit {
            if let OrderTarget::Group { group_id } = t.order.target {
                if !matches!(t.order.payload, OrderPayload::CancelOrder) {
                    active.insert(group_id);
                }
            }
        }
        active.len() as u32
    }

    pub(crate) fn has_immediate_order(
        &self,
        unit_idx: usize,
        units: &[Unit],
        scenario: &Scenario,
    ) -> bool {
        if !self.has_any_orders() {
            return false;
        }
        let u = &units[unit_idx];
        if Some(u.placement.id) == self.active_commander_id
            && !matches!(self.commander_self, CommanderSelfState::None)
        {
            return true;
        }
        if self
            .unit_overrides
            .get(unit_idx)
            .copied()
            .flatten()
            .is_some()
        {
            return true;
        }
        let mut cursor = u.placement.group;
        let mut depth = 0usize;
        while let Some(gid) = cursor {
            if self
                .group_orders
                .iter()
                .any(|g| g.group_id == gid && g.maneuver.is_some())
            {
                return true;
            }
            depth += 1;
            if depth > crate::groups::ENGINE_MAX_GROUP_DEPTH {
                break;
            }
            cursor = scenario.group(gid).and_then(|g| g.parent);
        }
        false
    }

    /// Records an active disobedience occurrence, deduplicating per `(group_id, kind)` over 5 s
    /// and forwarding to Commander POV intel with voice/messenger delay in Officer Mode.
    pub(crate) fn record_compliance(
        &mut self,
        unit_idx: usize,
        kind: ComplianceEventKind,
        scenario: &Scenario,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        let Some(u) = units.get(unit_idx) else {
            return;
        };
        let event = ComplianceEvent {
            tick,
            group_id: u.placement.group,
            unit_id: u.placement.id,
            kind,
        };
        if !self.events.push_compliance(event) {
            return;
        }
        if self
            .config
            .as_ref()
            .is_some_and(|c| c.player_faction == u.placement.faction)
        {
            let cmd = self.active_commander_idx(units).map(|i| &units[i]);
            self.intel
                .queue_compliance_report(event, Some(u), cmd, terrain, tick);
        }
        let _ = scenario;
    }

    /// Runs once per simulation tick before formations & decisions.
    pub(crate) fn step_pre_decisions(
        &mut self,
        scenario: &Scenario,
        terrain: Terrain<'_>,
        pre_observations: &[Vec<Sighting>],
        objectives: &ObjectiveSystem,
        subj: &mut OrderSubjects<'_>,
    ) {
        let tick = subj.tick;
        if !self.has_any_orders() {
            return;
        }
        if !self.pending_standing_plans.is_empty() {
            let standing = std::mem::take(&mut self.pending_standing_plans);
            for (gid, plan) in standing {
                let subtree = crate::groups::group_subtree_ids(&scenario.groups, gid);
                self.install_group_plan(scenario, subj, gid, &subtree, plan);
            }
        }
        if let Some(player_faction) = self.config.as_ref().map(|c| c.player_faction) {
            self.check_handover(scenario, subj.units, tick);
            self.dispatch_queued(scenario, subj.units, terrain, tick);
            self.deliver_due(scenario, subj, player_faction, terrain);
        }
        self.step_group_plans(scenario, subj, terrain, objectives);
        self.wake_finished_hesitations(scenario, subj.units, tick);
        self.settle_pinned_verdicts(scenario, subj.units, terrain, pre_observations);
        if self.enabled() {
            self.update_commander_follow(scenario, subj.units, terrain, subj.formations);
            self.note_commander_post(scenario, subj.units, terrain);
            let cmd_idx = self.active_commander_idx(subj.units);
            if let Some(cidx) = cmd_idx {
                objectives.record_commander_sight(
                    &subj.units[cidx],
                    terrain,
                    subj.units,
                    pre_observations.get(cidx),
                    &mut self.intel,
                );
            }
            self.note_squad_nerve(scenario, subj.units, terrain, tick);
            self.intel
                .step(scenario, subj.units, cmd_idx, objectives, terrain, tick);
            self.step_friendly_reports(scenario, subj, terrain);
        }
    }

    fn active_commander_idx(&self, units: &[Unit]) -> Option<usize> {
        let id = self.active_commander_id?;
        units.binary_search_by_key(&id, |u| u.placement.id).ok()
    }

    /// Who commands as things stand, and his effective experience: the active commander while he
    /// is fit, otherwise the man who takes over from him. `None` outside Officer Mode or when
    /// nobody is left to command.
    pub(crate) fn commander_now(
        &self,
        scenario: &Scenario,
        units: &[Unit],
    ) -> Option<(u32, OfficerExperience)> {
        let id = self.active_commander_id?;
        let faction = self.config.as_ref()?.player_faction;
        if self
            .active_commander_idx(units)
            .is_some_and(|idx| units[idx].is_combat_effective())
        {
            return Some((id, self.commander_experience));
        }
        let next = hierarchy::pick_handover_successor(scenario, units, faction, id)?;
        let experience = experience::handover_experience(units, next, self.commander_experience);
        Some((next, experience))
    }

    /// The commander keeps the experience he commanded with in an earlier battle.
    pub(crate) fn resume_command(&mut self, experience: OfficerExperience) {
        self.commander_experience = experience;
    }

    fn check_handover(&mut self, scenario: &Scenario, units: &mut [Unit], tick: u32) {
        let Some(prev_id) = self.active_commander_id else {
            return;
        };
        let next = self.commander_now(scenario, units);
        if next.is_some_and(|(id, _)| id == prev_id) {
            return;
        }
        self.commander_self = CommanderSelfState::None;
        self.commander_post = None;
        self.active_commander_id = next.map(|(id, _)| id);
        if let Some((new_id, experience)) = next {
            self.commander_experience = experience;
            let lag = (transport::HANDOVER_DISRUPTION_SECONDS / STEP).round() as u32;
            let until = tick.saturating_add(lag);
            self.handover_disruption_until = self.handover_disruption_until.max(until);
            self.events.push_handover(HandoverEvent {
                tick,
                previous_commander_id: prev_id,
                new_commander_id: new_id,
                disruption_until_tick: until,
            });
            if let Ok(idx) = units.binary_search_by_key(&new_id, |u| u.placement.id) {
                units[idx].needs_decision = true;
            }
        }
    }
}
