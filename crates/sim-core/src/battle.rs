//! Top-level simulation state machine: orchestrates fixed-step sustainment, perception,
//! morale (ADR 0014), staggered tactical decisions behind the morale gate, movement, combat, and
//! victory evaluation.

use crate::{
    formations::FormationSystem,
    morale::MoraleSystem,
    navigation::SearchScratch,
    objectives::ObjectiveSystem,
    orders::OrderSystem,
    perception,
    sharing::SharingState,
    spatial::SpatialGrid,
    terrain::TerrainCache,
    types::*,
    unit::{ThreatInfo, Unit},
    validation::validate_scenario,
};

#[cfg(not(target_arch = "wasm32"))]
use crate::battle_timer::RealTimer;
pub use crate::battle_timer::StepTimings;
pub(crate) use crate::battle_timer::{NoopTimer, StepTimer};

/// Rolling retention window (ticks) for impact events so 10 Hz / catch-up snapshots never miss shots.
const IMPACT_RETENTION_TICKS: u32 = 6;
/// Hard cap on retained impact events per battle to keep snapshots and memory strictly bounded.
pub const MAX_RECENT_IMPACTS: usize = 256;

pub use crate::snapshot::UnitInspection;
pub use frame::ViewerFrame;

mod decide;
mod frame;
mod step;
mod views;

pub struct Battle {
    scenario: Scenario,
    terrain: TerrainCache,
    spatial: SpatialGrid,
    scratch: SearchScratch,
    threats_buf: Vec<ThreatInfo>,
    allies_scratch: Vec<(usize, Point)>,
    allies_buf: Vec<Point>,
    pre_observations: Vec<Vec<perception::Sighting>>,
    post_observations: Vec<Vec<perception::Sighting>>,
    sight_marks: perception::SightMarks,
    /// Per unit: received a full routing plan (protected stage or capped fallback) this tick.
    routing_planned: Vec<bool>,
    /// Per unit: held in place waiting for a budgeted protected routing search (M7).
    routing_awaiting: Vec<bool>,
    /// Round-robin cursor ensuring fair protected-routing budget allocation across ticks (M7).
    routing_search_cursor: usize,
    /// Protected routing planner invocations on the most recent step (for budget instrumentation).
    last_step_routing_searches: usize,
    /// Wide investigation searches left this tick and whose turn it is (PERF-1).
    investigation_budget: decide::InvestigationBudget,
    moved: Vec<bool>,
    compliance_scratch: Vec<(usize, ComplianceEventKind)>,
    /// Per-tick buffers kept across ticks (PERF-3): routing grants, decisions, contact
    /// observations, and the combat stage's buffers.
    routing_granted: Vec<bool>,
    decision_scratch: Vec<Option<crate::decisions::Decision>>,
    contact_scratch: Vec<step::ContactObservation>,
    combat_scratch: crate::combat::CombatScratch,
    recent_impacts: Vec<ImpactEvent>,
    sharing: SharingState,
    morale: MoraleSystem,
    formations: FormationSystem,
    mounts: crate::mounts::MountSystem,
    objectives: ObjectiveSystem,
    orders: OrderSystem,
    /// Close-combat contact query radius; `0.0` when no unit can strike (ADR 0015).
    melee_radius: f64,
    units: Vec<Unit>,
    tick: u32,
    rng: u64,
    result: Option<BattleResult>,
}
impl Battle {
    pub fn new(scenario: Scenario) -> Result<Self, String> {
        let validation = validate_scenario(&scenario, true);
        if !validation.valid {
            return Err(validation
                .issues
                .iter()
                .map(|i| i.message.as_str())
                .collect::<Vec<_>>()
                .join(" "));
        }
        let mut units = Vec::with_capacity(scenario.units.len());
        for placement in &scenario.units {
            let (doctrine, _) = crate::groups::resolve_unit_doctrine(&scenario, placement);
            units.push(Unit::from_placement(
                placement.clone(),
                doctrine,
                &scenario.loadouts,
            )?);
        }
        units.sort_by_key(|u| u.placement.id);
        for u in &mut units {
            crate::melee::fix_at_start(u);
            crate::melee::draw_at_start(u);
        }
        let melee_radius = crate::melee::query_radius(&units);
        for u in &mut units {
            if !scenario.map.patrol.is_empty() {
                u.nav.patrol_index = (u.placement.id as usize) % scenario.map.patrol.len();
            }
        }
        let terrain = TerrainCache::new(&scenario.map);
        let spatial = SpatialGrid::new(scenario.map.width, scenario.map.height);
        let scratch = SearchScratch::new(terrain.width, terrain.height);
        let sharing = SharingState::new(&scenario.groups, &units);
        let morale = MoraleSystem::new(&scenario, &units);
        let formations = FormationSystem::new(&scenario, &units);
        let mounts = crate::mounts::MountSystem::new(&scenario, units.len());
        let objectives = ObjectiveSystem::new(&scenario);
        let orders = OrderSystem::new(&scenario, &units);
        let unit_count = units.len();
        Ok(Self {
            rng: scenario.seed as u64 + 1,
            scenario,
            terrain,
            spatial,
            scratch,
            threats_buf: Vec::new(),
            allies_scratch: Vec::new(),
            allies_buf: Vec::new(),
            pre_observations: vec![Vec::new(); unit_count],
            post_observations: vec![Vec::new(); unit_count],
            sight_marks: perception::SightMarks::default(),
            routing_planned: vec![false; unit_count],
            routing_awaiting: vec![false; unit_count],
            routing_search_cursor: 0,
            last_step_routing_searches: 0,
            investigation_budget: Default::default(),
            moved: vec![false; unit_count],
            compliance_scratch: Vec::new(),
            routing_granted: Vec::new(),
            decision_scratch: Vec::new(),
            contact_scratch: Vec::new(),
            combat_scratch: Default::default(),
            recent_impacts: Vec::new(),
            sharing,
            morale,
            formations,
            mounts,
            objectives,
            orders,
            melee_radius,
            units,
            tick: 0,
            result: None,
        })
    }
    pub fn is_finished(&self) -> bool {
        self.result.is_some()
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn elapsed(&self) -> f64 {
        self.tick as f64 * crate::definitions::STEP
    }
    pub fn unit_count(&self) -> usize {
        self.units.len()
    }
    pub fn result(&self) -> Option<&BattleResult> {
        self.result.as_ref()
    }
    /// Acting-leader query (ADR 0010): designated leader if alive and a direct member of
    /// `group_id`, else lowest living direct-member unit ID, else `None`.
    pub fn acting_leader(&self, group_id: u32) -> Option<u32> {
        crate::groups::acting_leader(&self.scenario.groups, &self.units, group_id)
    }
    /// Explicitly transitions a group's formation, applying deployment inertia (ADR 0018 §6).
    pub fn set_group_formation(&mut self, group_id: u32, formation: Formation) -> bool {
        self.formations
            .set_group_formation(group_id, formation, &mut self.units, self.tick)
    }
    /// Queues a live Officer Mode order at the current tick boundary (ADR 0021 Part B).
    pub fn queue_order(&mut self, input: OrderInput) -> Result<u32, String> {
        self.orders.queue_order(input, &self.scenario, self.tick)
    }
    /// Runs `queue_order`'s validation without queuing: `Err` carries the refusal it would give.
    pub fn check_order(&self, input: &OrderInput) -> Result<(), String> {
        self.orders.check_order(input, &self.scenario).map(|_| ())
    }
    /// Active physical commander unit ID in Officer Mode (`None` outside Officer Mode or if none survive).
    pub fn active_commander_id(&self) -> Option<u32> {
        self.orders.active_commander_id()
    }
    /// Officer Mode configuration when enabled on this battle's scenario.
    pub fn officer_mode_config(&self) -> Option<&OfficerModeConfig> {
        self.orders.config()
    }
    /// Complete tick-stamped command log for deterministic `(scenario, seed, order_log)` replay.
    pub fn order_log(&self) -> &[CommandOrder] {
        self.orders.order_log()
    }
    /// Presentation snapshot for Officer Mode HUD & map overlays (`None` outside Officer Mode).
    pub fn officer_snapshot(&self) -> Option<OfficerSnapshot> {
        self.officer_snapshot_for_viewer(&Viewer::AllSeeing)
    }
    /// Viewer-filtered Officer Mode snapshot (delays distant events for `Viewer::Commander`).
    pub fn officer_snapshot_for_viewer(&self, viewer: &Viewer) -> Option<OfficerSnapshot> {
        self.orders
            .snapshot_for_viewer(viewer, &self.scenario, &self.units)
    }
    pub fn recent_compliance(&self) -> &[ComplianceEvent] {
        self.orders.recent_compliance()
    }
    pub fn recent_contingencies(&self) -> &[ContingencyEvent] {
        self.orders.recent_contingencies()
    }
    /// Recent reports of completed plan steps sent to waiting squads (ADR 0024 §2a).
    pub fn recent_step_reports(&self) -> &[StepReport] {
        self.orders.recent_step_reports()
    }
    /// Test access to runtime units (morale tests inject state and inspect latches).
    #[cfg(test)]
    pub(crate) fn units_for_test(&self) -> &[Unit] {
        &self.units
    }
    #[cfg(test)]
    pub(crate) fn units_mut_for_test(&mut self) -> &mut [Unit] {
        &mut self.units
    }
    /// The settled pinned obey/disobey verdict for `idx`'s current order (ADR 0024 §4).
    #[cfg(test)]
    pub(crate) fn pinned_verdict_for_test(&self, idx: usize) -> Option<bool> {
        self.orders.pinned_verdict_for_test(idx)
    }
    #[cfg(test)]
    pub(crate) fn mounts_for_test(&self) -> &[crate::mounts::MountRuntime] {
        self.mounts.mounts_for_test()
    }
    #[cfg(test)]
    pub(crate) fn mounts_mut_for_test(&mut self) -> &mut [crate::mounts::MountRuntime] {
        self.mounts.mounts_mut_for_test()
    }
    #[cfg(test)]
    pub(crate) fn last_step_routing_searches(&self) -> usize {
        self.last_step_routing_searches
    }
    /// Test helper for verifying ungrouped battles are bit-identical with sharing enabled vs disabled.
    #[cfg(test)]
    pub fn set_sharing_enabled(&mut self, enabled: bool) {
        self.sharing.set_enabled(enabled);
    }
    /// Immediately concludes an unfinished battle as a draw (`reason: "stopped"`).
    /// Preserves the existing terminal result if the battle has already ended.
    pub fn stop(&mut self) -> BattleResult {
        if let Some(result) = &self.result {
            return result.clone();
        }
        let result = crate::results::stopped(&self.scenario, &self.units, self.tick);
        self.result = Some(result.clone());
        result
    }
    pub fn step(&mut self) {
        self.step_with(&mut NoopTimer);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn step_profiled(&mut self) -> StepTimings {
        let mut timer = RealTimer::new();
        self.step_with(&mut timer);
        timer.timings
    }
}

#[cfg(test)]
#[path = "battle_tests.rs"]
mod tests;
