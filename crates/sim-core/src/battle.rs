//! Top-level simulation state machine: orchestrates fixed-step sustainment, perception,
//! morale (ADR 0014), staggered tactical decisions behind the morale gate, movement, combat, and
//! victory evaluation.

use crate::{
    formations::FormationSystem, morale::MoraleSystem, objectives::ObjectiveSystem,
    orders::OrderSystem, perception, sharing::SharingState, spatial::SpatialGrid,
    terrain::TerrainCache, types::*, unit::Unit, validation::validate_scenario,
};

#[cfg(not(target_arch = "wasm32"))]
use crate::battle_timer::RealTimer;
pub use crate::battle_timer::StepTimings;
pub(crate) use crate::battle_timer::{NoopTimer, StepTimer};

/// Rolling retention window (ticks) for impact events. It covers the longest run of ticks the
/// Worker can leave between two published frames, 12: 7 not yet published at 4× and a full
/// 5-step catch-up (`apps/web/src/lib/worker-pacing.ts`, checked by `impact-delivery.spec.ts`).
const IMPACT_RETENTION_TICKS: u32 = 12;
/// Hard cap on retained impact events per battle to keep snapshots and memory strictly bounded.
pub const MAX_RECENT_IMPACTS: usize = 256;

pub use conduct::{ConductRecord, DressingRecord};
pub use frame::ViewerFrame;
pub use record::{EngagementRecord, RecordRefusal, SquadTally};

mod aid;
mod conduct;
mod decide;
mod frame;
mod last_grenades;
mod record;
mod scratch;
mod stalemate;
mod step;
mod views;

pub struct Battle {
    scenario: Scenario,
    terrain: TerrainCache,
    delta: TerrainDelta,
    spatial: SpatialGrid,
    /// Reused per-tick buffers and the search budgets (`battle/scratch.rs`).
    scratch: scratch::BattleScratch,
    pre_observations: Vec<Vec<perception::Sighting>>,
    post_observations: Vec<Vec<perception::Sighting>>,
    sight_marks: perception::SightMarks,
    /// Per unit: moved this tick; morale reads it on the next tick.
    moved: Vec<bool>,
    recent_impacts: Vec<ImpactEvent>,
    /// Opt-in omniscient per-round log for the bench (`shot_log`); `None` unless enabled.
    shot_log: Option<Vec<crate::shot_log::ShotRecord>>,
    /// Shot hits per side (`results::tally_shots`), counted as each tick's impacts land.
    shot_tally: Vec<crate::results::ShotTally>,
    sharing: SharingState,
    command_areas: crate::command::CommandAreas,
    morale: MoraleSystem,
    formations: FormationSystem,
    mounts: crate::mounts::MountSystem,
    /// Hasty rifle-pit scrapes (ADR 0031 §5).
    earthworks: crate::earthworks::EarthworkSystem,
    objectives: ObjectiveSystem,
    orders: OrderSystem,
    /// Close-combat contact query radius; `0.0` when no unit can strike (ADR 0015).
    melee_radius: f64,
    units: Vec<Unit>,
    tick: u32,
    rng: u64,
    stalemate: stalemate::StalemateWatch,
    result: Option<BattleResult>,
}
impl Battle {
    pub fn new(scenario: Scenario) -> Result<Self, String> {
        let validation = validate_scenario(&scenario, true);
        let seed = scenario.seed;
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
        let scratch = scratch::BattleScratch::new(terrain.width, terrain.height);
        let sharing = SharingState::new(&scenario.groups, &units);
        let command_areas = crate::command::CommandAreas::new(&scenario, &units);
        let morale = MoraleSystem::new(&scenario, &units);
        let formations = FormationSystem::new(&scenario, &units);
        let mounts = crate::mounts::MountSystem::new(&scenario, units.len());
        let objectives = ObjectiveSystem::new(&scenario);
        let earthworks = crate::earthworks::EarthworkSystem::new(&units);
        let orders = OrderSystem::new(&scenario, &units);
        let unit_count = units.len();
        let faction_count = scenario.factions.len();
        Ok(Self {
            rng: scenario.seed as u64 + 1,
            scenario,
            terrain,
            delta: TerrainDelta::default(),
            spatial,
            scratch,
            pre_observations: vec![Vec::new(); unit_count],
            post_observations: vec![Vec::new(); unit_count],
            sight_marks: perception::SightMarks::seeded(seed),
            moved: vec![false; unit_count],
            recent_impacts: Vec::new(),
            shot_log: None,
            shot_tally: vec![Default::default(); faction_count],
            sharing,
            command_areas,
            morale,
            formations,
            mounts,
            earthworks,
            objectives,
            orders,
            melee_radius,
            units,
            tick: 0,
            stalemate: Default::default(),
            result: None,
        })
    }
    /// Starts or stops the omniscient per-round shot log (`shot_log`, bench only). Recording
    /// never changes how the battle plays out. Drain it with `take_shot_records`; it is
    /// unbounded otherwise.
    pub fn record_shots(&mut self, on: bool) {
        self.shot_log = on.then(Vec::new);
    }
    /// Takes every shot recorded since the last call (empty when recording is off).
    pub fn take_shot_records(&mut self) -> Vec<crate::shot_log::ShotRecord> {
        self.shot_log
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }
    /// Bench fixtures only (`sim-bench range1914`): keeps soldier `unit_id` unhurt, like a range
    /// target or a firer whose rounds should be counted whatever happens to him. Call before each
    /// step; it restores his hit points (to an unreachable 10 000) and clears his wounds. With
    /// `calm` it also restores his morale and clears his suppression; without, he still feels
    /// incoming fire. Not for play: it changes the battle. Returns whether the soldier exists.
    #[doc(hidden)]
    pub fn bench_keep_unhurt(&mut self, unit_id: u32, calm: bool) -> bool {
        let Ok(idx) = self
            .units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
        else {
            return false;
        };
        let u = &mut self.units[idx];
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
        if let Some(m) = u.morale.as_mut().filter(|_| calm) {
            (m.morale, m.suppression) = (100.0, 0.0);
        }
        true
    }
    /// Bench fixtures only (`sim-bench hitchman1951`): soldier `observer` has identified
    /// `target` where he stands now, as a man watching a known lane would. Not for play: it
    /// changes the battle. Returns whether both soldiers exist.
    #[doc(hidden)]
    pub fn bench_identify(&mut self, observer: u32, target: u32) -> bool {
        let index = |id: u32| {
            self.units
                .binary_search_by_key(&id, |u| u.placement.id)
                .ok()
        };
        let (Some(i), Some(j)) = (index(observer), index(target)) else {
            return false;
        };
        let position = self.units[j].nav.position;
        self.sight_marks
            .identify(self.units.len(), i, j, position, self.tick);
        true
    }
    /// Bench fixtures only (`sim-bench hitchman1951`): puts soldier `unit_id` at `position` at
    /// once, like a pop-up target, and clears any walk. Call before each step to keep him there.
    /// Not for play: it changes the battle. Returns whether the soldier exists.
    #[doc(hidden)]
    pub fn bench_place(&mut self, unit_id: u32, position: Point) -> bool {
        let Ok(idx) = self
            .units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
        else {
            return false;
        };
        let nav = &mut self.units[idx].nav;
        nav.position = position;
        nav.goal = None;
        true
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
        let payload = input.payload;
        let seq = self
            .orders
            .queue_order(input, &self.scenario, self.tick, &self.units)?;
        if let OrderPayload::RequestFire { center } = payload {
            let faction = self.orders.config().unwrap().player_faction;
            let battery = self
                .scenario
                .map
                .battlefield
                .as_mut()
                .unwrap()
                .batteries
                .iter_mut()
                .find(|a| a.faction == faction)
                .unwrap();
            battery.target = center;
            battery.hold_for_orders = false;
            battery.requested = true;
            battery.start_seconds = battery.start_seconds.max(self.tick.div_ceil(20) + 5);
        }
        Ok(seq)
    }
    /// Runs `queue_order`'s validation without queuing: `Err` carries the refusal it would give.
    pub fn check_order(&self, input: &OrderInput) -> Result<(), String> {
        self.orders
            .check_order(input, &self.scenario, &self.units)
            .map(|_| ())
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
            .snapshot_for_viewer(viewer, &self.scenario, &self.units, self.tick)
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
    pub(crate) fn orders_mut_for_test(&mut self) -> &mut OrderSystem {
        &mut self.orders
    }

    #[cfg(test)]
    pub(crate) fn units_mut_for_test(&mut self) -> &mut [Unit] {
        &mut self.units
    }
    /// Has every soldier identify every enemy where he stands now (`recognition.rs`), for
    /// fixtures that test fire rather than identification.
    #[cfg(test)]
    pub(crate) fn identify_all_for_test(&mut self) {
        self.sight_marks = perception::SightMarks::identified_for_test(&self.units, self.tick);
    }
    /// Has unit `observer` identify unit `target` where he stands now (`recognition.rs`), for
    /// fixtures that open with a soldier already engaged with a man.
    #[cfg(test)]
    pub(crate) fn identify_for_test(&mut self, observer: u32, target: u32) {
        let index = |id: u32| {
            self.units
                .binary_search_by_key(&id, |u| u.placement.id)
                .expect("unit present")
        };
        let (i, j) = (index(observer), index(target));
        let position = self.units[j].nav.position;
        self.sight_marks
            .identify_for_test(self.units.len(), i, j, position, self.tick);
    }
    /// The settled pinned obey/disobey verdict for `idx`'s current order (ADR 0024 §4).
    #[cfg(test)]
    pub(crate) fn pinned_verdict_for_test(&self, idx: usize) -> Option<bool> {
        self.orders.pinned_verdict_for_test(idx)
    }
    #[cfg(test)]
    pub(crate) fn earthworks_for_test(&self) -> &crate::earthworks::EarthworkSystem {
        &self.earthworks
    }
    #[cfg(test)]
    pub(crate) fn serves_lost_gun_for_test(&self, unit_idx: usize) -> bool {
        self.mounts.serves_lost_gun(unit_idx, &self.units)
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
        self.scratch.routing.last_step_searches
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
        let result =
            crate::results::stopped(&self.scenario, &self.units, &self.shot_tally, self.tick);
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
#[path = "battle_artillery_tests.rs"]
mod artillery_tests;

#[cfg(test)]
#[path = "battle_tests.rs"]
mod tests;
