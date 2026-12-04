//! Top-level simulation state machine: orchestrates fixed-step sustainment, perception,
//! morale (ADR 0014), staggered tactical decisions behind the morale gate, movement, combat, and
//! victory evaluation.

use crate::{
    decisions,
    definitions::TUNING,
    formations::FormationSystem,
    morale::{self, MoraleSystem},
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepTimings {
    pub sustainment_ns: u64,
    pub perception_ns: u64,
    pub decisions_ns: u64,
    pub movement_ns: u64,
    pub post_perception_ns: u64,
    pub item_actions_ns: u64,
    pub combat_ns: u64,
    pub results_ns: u64,
}
impl StepTimings {
    pub fn total_ns(&self) -> u64 {
        self.sustainment_ns
            + self.perception_ns
            + self.decisions_ns
            + self.movement_ns
            + self.post_perception_ns
            + self.item_actions_ns
            + self.combat_ns
            + self.results_ns
    }
}

pub(crate) trait StepTimer {
    fn mark_sustainment(&mut self);
    fn mark_perception(&mut self);
    fn mark_decisions(&mut self);
    fn mark_movement(&mut self);
    fn mark_post_perception(&mut self);
    fn mark_item_actions(&mut self);
    fn mark_combat(&mut self);
    fn mark_results(&mut self);
}

pub(crate) struct NoopTimer;
impl StepTimer for NoopTimer {
    #[inline(always)]
    fn mark_sustainment(&mut self) {}
    #[inline(always)]
    fn mark_perception(&mut self) {}
    #[inline(always)]
    fn mark_decisions(&mut self) {}
    #[inline(always)]
    fn mark_movement(&mut self) {}
    #[inline(always)]
    fn mark_post_perception(&mut self) {}
    #[inline(always)]
    fn mark_item_actions(&mut self) {}
    #[inline(always)]
    fn mark_combat(&mut self) {}
    #[inline(always)]
    fn mark_results(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
struct RealTimer {
    last: std::time::Instant,
    timings: StepTimings,
}
#[cfg(not(target_arch = "wasm32"))]
impl RealTimer {
    fn new() -> Self {
        Self {
            last: std::time::Instant::now(),
            timings: StepTimings::default(),
        }
    }
    fn lap(&mut self) -> u64 {
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(self.last).as_nanos() as u64;
        self.last = now;
        elapsed
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl StepTimer for RealTimer {
    fn mark_sustainment(&mut self) {
        self.timings.sustainment_ns = self.lap();
    }
    fn mark_perception(&mut self) {
        self.timings.perception_ns = self.lap();
    }
    fn mark_decisions(&mut self) {
        self.timings.decisions_ns = self.lap();
    }
    fn mark_movement(&mut self) {
        self.timings.movement_ns = self.lap();
    }
    fn mark_post_perception(&mut self) {
        self.timings.post_perception_ns = self.lap();
    }
    fn mark_item_actions(&mut self) {
        self.timings.item_actions_ns = self.lap();
    }
    fn mark_combat(&mut self) {
        self.timings.combat_ns = self.lap();
    }
    fn mark_results(&mut self) {
        self.timings.results_ns = self.lap();
    }
}

/// Rolling retention window (ticks) for impact events so 10 Hz / catch-up snapshots never miss shots.
const IMPACT_RETENTION_TICKS: u32 = 6;
/// Hard cap on retained impact events per battle to keep snapshots and memory strictly bounded.
pub const MAX_RECENT_IMPACTS: usize = 256;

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
    moved: Vec<bool>,
    recent_impacts: Vec<ImpactEvent>,
    sharing: SharingState,
    morale: MoraleSystem,
    formations: FormationSystem,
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
            moved: vec![false; unit_count],
            recent_impacts: Vec::new(),
            sharing,
            morale,
            formations,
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
        self.orders.snapshot(&self.units)
    }
    /// Viewer-filtered group presentation cues (formation, heading, leader, reorg, volley).
    pub fn group_snapshots_for_viewer(&self, viewer: &Viewer) -> Vec<GroupSnapshot> {
        self.formations
            .group_snapshots_for_viewer(viewer, &self.units, self.tick)
    }
    /// Viewer-filtered territorial objective snapshots (ADR 0020 §5); read-only.
    pub fn objectives_for_viewer(&self, viewer: &Viewer) -> Vec<ObjectiveZoneSnapshot> {
        let terrain = self.terrain.view(&self.scenario.map);
        let vis = crate::fog::ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            terrain,
            self.tick,
            viewer,
        );
        self.objectives.snapshots_for_viewer(
            viewer,
            &vis,
            &self.units,
            terrain,
            self.orders.intel(),
        )
    }
    /// Returns bounded recent impact events strictly newer than `after_tick`.
    pub fn impacts_since(&self, after_tick: u32) -> Vec<ImpactEvent> {
        self.impacts_since_for_viewer(&Viewer::AllSeeing, after_tick)
    }
    /// Returns bounded recent impact events newer than `after_tick`, omitting `origin` when the
    /// shooter is unseen by `viewer` (ADR 0011, Phase 12).
    pub fn impacts_since_for_viewer(&self, viewer: &Viewer, after_tick: u32) -> Vec<ImpactEvent> {
        let filtered: Vec<ImpactEvent> = self
            .recent_impacts
            .iter()
            .filter(|event| event.tick > after_tick)
            .cloned()
            .collect();
        if matches!(viewer, Viewer::AllSeeing) {
            return filtered;
        }
        let terrain = self.terrain.view(&self.scenario.map);
        let vis = crate::fog::ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            terrain,
            self.tick,
            viewer,
        );
        vis.filter_impacts(&filtered, &self.units)
    }
    /// Writes fixed-stride little-endian binary records (`COMPACT_UNIT_BYTES` bytes per unit)
    /// for all units without serializing nested inventory JSON.
    pub fn write_compact_units(&self, out: &mut Vec<u8>) {
        self.write_compact_units_for_viewer(&Viewer::AllSeeing, out);
    }
    /// Writes fixed-stride binary records only for units visible under `viewer`, returning the
    /// number of unit records written (omitting unseen enemies in non-omniscient views).
    pub fn write_compact_units_for_viewer(&self, viewer: &Viewer, out: &mut Vec<u8>) -> usize {
        let terrain = self.terrain.view(&self.scenario.map);
        let vis = crate::fog::ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            terrain,
            self.tick,
            viewer,
        );
        crate::compact_snapshot::write_units(
            &self.units,
            &self.scenario.map,
            &self.terrain,
            terrain,
            self.tick,
            vis.visible_flags(),
            vis.viewer_unit_flags(),
            out,
        )
    }
    /// Computes the deduplicated known enemy contacts for `viewer` (empty for `AllSeeing`).
    pub fn viewer_contacts(&self, viewer: &Viewer) -> Vec<ViewerContact> {
        if matches!(viewer, Viewer::AllSeeing) {
            return Vec::new();
        }
        let terrain = self.terrain.view(&self.scenario.map);
        let vis = crate::fog::ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            terrain,
            self.tick,
            viewer,
        );
        let extra = if matches!(viewer, Viewer::Commander { .. }) {
            self.orders
                .intel()
                .map(|ci| ci.viewer_contacts(self.tick))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        vis.viewer_contacts_with_extra(&self.units, self.tick, &extra)
    }
    /// Returns `(version, InventorySnapshot)` for `unit_id` only when its inventory version
    /// differs from `last_version` (pass `0` for initial fetch).
    pub fn unit_inventory_if_changed(
        &self,
        unit_id: u32,
        last_version: u32,
    ) -> Option<(u32, InventorySnapshot)> {
        self.unit_inventory_if_changed_for_viewer(&Viewer::AllSeeing, unit_id, last_version)
    }
    /// Viewer-gated variant of `unit_inventory_if_changed`; returns `None` for hidden enemies.
    pub fn unit_inventory_if_changed_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
        last_version: u32,
    ) -> Option<(u32, InventorySnapshot)> {
        if !matches!(viewer, Viewer::AllSeeing) {
            let terrain = self.terrain.view(&self.scenario.map);
            let vis = crate::fog::ViewerVisibility::compute(
                &self.scenario,
                &self.units,
                &self.post_observations,
                terrain,
                self.tick,
                viewer,
            );
            if !vis.is_id_visible(&self.units, unit_id) {
                return None;
            }
        }
        let unit = self
            .units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
            .map(|idx| &self.units[idx])
            .or_else(|| self.units.iter().find(|u| u.placement.id == unit_id))?;
        let version = unit.inventory.version();
        (version != last_version).then(|| (version, unit.inventory.snapshot()))
    }
    /// Returns the inspected unit's currently known contacts (seen and reported, unexpired)
    /// for UI inspection in compact-snapshot mode.
    pub fn unit_contacts(&self, unit_id: u32) -> Option<Vec<ContactSnapshot>> {
        self.unit_contacts_for_viewer(&Viewer::AllSeeing, unit_id)
    }
    /// Viewer-gated variant of `unit_contacts`; hides contacts for unseen or hostile units.
    pub fn unit_contacts_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<Vec<ContactSnapshot>> {
        self.unit_contacts_and_morale_for_viewer(viewer, unit_id)
            .map(|(contacts, _)| contacts)
    }
    /// Viewer-gated live morale readout for the inspected unit in compact-snapshot mode
    /// (`None` for unseen or hostile units, and for units without a morale model).
    pub fn unit_morale_for_viewer(&self, viewer: &Viewer, unit_id: u32) -> Option<MoraleSnapshot> {
        self.unit_contacts_and_morale_for_viewer(viewer, unit_id)
            .and_then(|(_, morale)| morale)
    }
    /// Viewer-gated contacts and live morale readout computed in a single visibility pass.
    pub fn unit_contacts_and_morale_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<(Vec<ContactSnapshot>, Option<MoraleSnapshot>)> {
        self.unit_inspection_for_viewer(viewer, unit_id)
            .map(|(contacts, morale, _)| (contacts, morale))
    }
    /// Viewer-gated contacts, live morale, and live weapon status computed in one visibility pass.
    pub fn unit_inspection_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<(
        Vec<ContactSnapshot>,
        Option<MoraleSnapshot>,
        Option<WeaponStatusSnapshot>,
    )> {
        let idx = self
            .units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
            .or_else(|| self.units.iter().position(|u| u.placement.id == unit_id))?;
        let unit = &self.units[idx];
        if !matches!(viewer, Viewer::AllSeeing) {
            let terrain = self.terrain.view(&self.scenario.map);
            let vis = crate::fog::ViewerVisibility::compute(
                &self.scenario,
                &self.units,
                &self.post_observations,
                terrain,
                self.tick,
                viewer,
            );
            if !vis.is_index_visible(idx) {
                return None;
            }
            if !vis.is_viewer_unit(idx) {
                return Some((Vec::new(), None, None));
            }
        }
        Some((
            unit.perception.contacts_snapshot(self.tick),
            unit.morale.as_ref().map(|m| m.snapshot()),
            unit.weapon_status_snapshot(self.tick),
        ))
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
    fn step_with<T: StepTimer>(&mut self, timer: &mut T) {
        if self.result.is_some() {
            return;
        }
        #[cfg(test)]
        {
            self.terrain.sync_if_mutated(&self.scenario.map);
            let n = self.units.len();
            if self.pre_observations.len() != n {
                self.pre_observations.resize_with(n, Vec::new);
                self.post_observations.resize_with(n, Vec::new);
                self.moved.resize(n, false);
            }
        }
        self.tick += 1;
        for u in &mut self.units {
            crate::sustainment::advance(u);
        }
        morale::noise::decay(&mut self.units);
        if self.morale.enabled() {
            // Stance changes land before perception so pre- and post-movement sight agree.
            morale::apply_stance_transitions(&mut self.units, self.tick);
        }
        timer.mark_sustainment();
        let terrain = self.terrain.view(&self.scenario.map);
        self.spatial.rebuild(&self.units);
        // Sight is refreshed every tick for each living unit via the spatial grid; far pairs are
        // sampled on a staggered cadence and otherwise hold last tick's result (perception.rs).
        for i in 0..self.units.len() {
            perception::observe_all_with_grid(
                &self.units,
                &self.spatial,
                terrain,
                i,
                self.tick,
                &self.post_observations[i],
                perception::far_sample_due(self.units[i].placement.id, self.tick),
                &mut self.sight_marks,
                &mut self.pre_observations[i],
            );
        }
        let mut contacts = Vec::new();
        for (i, seen) in self.pre_observations.iter().enumerate() {
            if !self.units[i].can_act() {
                continue;
            }
            contacts.clear();
            contacts.extend(seen.iter().map(|s| {
                let u = &self.units[s.index];
                (
                    u.placement.id,
                    u.placement.faction,
                    s.position,
                    s.def,
                    s.observed_tick,
                )
            }));
            let had_target = self.units[i].perception.target.is_some();
            let changed = self.units[i]
                .perception
                .update_observations(self.tick, &contacts);
            // Option R: tactics may ignore a switch between visible targets (cadence decides).
            let retarget = had_target && !contacts.is_empty();
            if changed && (self.units[i].def.tactics.decide_on_retarget || !retarget) {
                self.units[i].needs_decision = true;
            }
        }
        self.sharing
            .step(&mut self.units, terrain, self.tick, &mut self.rng);
        if self.morale.update(
            &mut self.units,
            &self.spatial,
            terrain,
            &self.scenario,
            self.tick,
            &self.moved,
            &self.pre_observations,
            &mut self.rng,
        ) {
            // A fled unit leaves the spatial grid immediately so same-tick ally/combat queries
            // never see it even if no unit moves this tick.
            self.spatial.rebuild(&self.units);
        }
        self.orders.step_pre_decisions(
            &self.scenario,
            &mut self.units,
            terrain,
            &self.pre_observations,
            &mut self.formations,
            &self.objectives,
            self.tick,
        );
        self.formations.step_pre_decisions(
            &mut self.units,
            &self.scenario,
            terrain,
            &self.pre_observations,
            self.tick,
        );
        timer.mark_perception();
        let mut decisions = Vec::with_capacity(self.units.len());
        // Protected routing searches left this tick (option I) with fair round-robin service (M7).
        let n_units = self.units.len();
        self.routing_planned.clear();
        self.routing_planned.resize(n_units, false);
        self.routing_awaiting.clear();
        self.routing_awaiting.resize(n_units, false);
        self.last_step_routing_searches = 0;
        let mut routing_granted = vec![false; n_units];
        if n_units > 0 && crate::definitions::ROUTING_SEARCHES_PER_TICK > 0 {
            let mut remaining = crate::definitions::ROUTING_SEARCHES_PER_TICK;
            let start = self.routing_search_cursor % n_units;
            for offset in 0..n_units {
                if remaining == 0 {
                    break;
                }
                let i = (start + offset) % n_units;
                let u = &self.units[i];
                if !u.can_act() || !u.is_broken() || morale::keeps_routing_route(u, self.tick) {
                    continue;
                }
                let tactics = u.def.tactics;
                let phase = u.placement.id.wrapping_mul(7);
                let window = tactics.quiet_decision_interval_ticks;
                if tactics.stagger_first_decision
                    && self.tick <= window
                    && !self.tick.wrapping_add(phase).is_multiple_of(window)
                {
                    continue;
                }
                routing_granted[i] = true;
                remaining -= 1;
                self.routing_search_cursor = (i + 1) % n_units;
            }
        }
        for (i, &granted) in routing_granted.iter().enumerate() {
            let tactics = self.units[i].def.tactics;
            let id = self.units[i].placement.id;
            // Coprime phase multiplier interleaves consecutive faction IDs across 10/20-tick
            // windows so placing faction 0 then faction 1 never grants one side an early volley.
            let phase = id.wrapping_mul(7);
            // First decisions (and route plans) spread over the quiet cadence window (option F).
            let window = tactics.quiet_decision_interval_ticks;
            if tactics.stagger_first_decision
                && self.tick <= window
                && !self.tick.wrapping_add(phase).is_multiple_of(window)
                && !self
                    .orders
                    .has_immediate_order(i, &self.units, &self.scenario)
            {
                decisions.push(None);
                continue;
            }
            let pos = self.units[i].nav.position;
            let in_contact = self.pre_observations[i]
                .first()
                .is_some_and(|s| s.position.distance(pos) <= tactics.contact_radius);
            let interval = if in_contact {
                TUNING.decision_interval_ticks
            } else {
                tactics.quiet_decision_interval_ticks
            };
            let cadence_due = self.tick.wrapping_add(phase).is_multiple_of(interval);
            // A broken soldier without a current route (a stage reached, or stale) asks at once.
            let routing_due = self.units[i].is_broken()
                && !morale::keeps_routing_route(&self.units[i], self.tick);
            if !self.units[i].can_act()
                || (!cadence_due && !self.units[i].needs_decision && !routing_due)
            {
                decisions.push(None);
                continue;
            }
            let unit = &self.units[i];
            if unit.is_broken() {
                if morale::keeps_routing_route(unit, self.tick) {
                    decisions.push(None);
                    continue;
                }
                let edge = self.morale.retreat_edge(unit.placement.faction);
                if !granted {
                    // Wait for a budgeted search: keep any route still being followed, else run
                    // straight back on a fastest route; if straight-back is blocked, hold pending
                    // a budgeted turn without falling through into an uncapped search (M7).
                    if unit.combat.behavior == Behavior::Routing
                        && unit
                            .nav
                            .goal
                            .is_some_and(|g| unit.nav.route.is_following(g))
                    {
                        decisions.push(None);
                        continue;
                    }
                    if let Some(decision) = morale::interim_routing_decision(
                        unit,
                        edge,
                        self.tick,
                        terrain,
                        &mut self.scratch,
                    ) {
                        decisions.push(Some(decision));
                        continue;
                    }
                    self.routing_awaiting[i] = true;
                    decisions.push(Some(decisions::Decision::hold(
                        Behavior::Routing,
                        None,
                        unit.nav.patrol_index,
                    )));
                    continue;
                }
                self.routing_planned[i] = true;
                self.last_step_routing_searches += 1;
                decisions.push(Some(morale::routing_decision(
                    unit,
                    edge,
                    self.tick,
                    terrain,
                    &mut self.scratch,
                    &mut self.threats_buf,
                )));
                continue;
            }
            let patrol_direction = self
                .scenario
                .faction(unit.placement.faction)
                .map(|f| f.patrol_direction)
                .unwrap_or_default();
            let visible_enemy = self.pre_observations[i].first().map(|s| ThreatInfo {
                position: s.position,
                def: s.def,
            });
            self.allies_buf.clear();
            if unit.withdrawing() {
                self.allies_scratch.clear();
                let my_pos = unit.nav.position;
                let my_faction = unit.placement.faction;
                let my_id = unit.placement.id;
                let radius = unit.def.tactics.fallback_radius;
                self.spatial
                    .query_ally_radius(my_pos, radius, my_faction, |entry| {
                        if entry.id != my_id
                            && !self.scenario.is_hostile(entry.faction, my_faction)
                            && my_pos.distance(entry.position) <= radius
                        {
                            self.allies_scratch.push((entry.index(), entry.position));
                        }
                    });
                self.allies_scratch.sort_by_key(|&(idx, _)| idx);
                self.allies_buf
                    .extend(self.allies_scratch.iter().map(|&(_, p)| p));
            }
            let proposal = decisions::decide_with(
                &decisions::DecisionInput {
                    unit,
                    visible_enemy,
                    visible_enemy_revealed: self.pre_observations[i].first().is_some_and(|s| {
                        s.fresh && self.tick < self.units[s.index].combat.revealed_until
                    }),
                    tick: self.tick,
                    allies: &self.allies_buf,
                    formation: self.formations.directive(i, &self.units, self.tick),
                    order: self
                        .orders
                        .directive(i, &self.units, &self.scenario, terrain),
                },
                terrain,
                &mut self.scratch,
                &mut self.threats_buf,
                patrol_direction,
            );
            // Morale decides whether this soldier complies (ADR 0014 §10).
            decisions.push(Some(morale::gate(proposal, unit)));
        }
        for (i, (u, decision)) in self.units.iter_mut().zip(decisions).enumerate() {
            if let Some(decision) = decision {
                let fallback = decision.fallback_goal;
                let old_fallback = u.nav.fallback_goal;
                u.combat.behavior = decision.behavior;
                let planned = self.routing_planned[i];
                let awaiting = self.routing_awaiting[i];
                if let Some(m) = u.morale.as_mut() {
                    if u.combat.behavior == Behavior::Routing {
                        if planned {
                            m.routing_planned_tick = Some(self.tick);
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
                if let Some(route) = decision.route {
                    u.nav.route = route;
                }
                if decision.mark_investigated {
                    u.perception.mark_primary_investigated();
                }
                // A soldier waiting for this tick's search budget (interim fastest retreat or held
                // on a blocked straight-back edge) keeps asking; a full plan holds until replan.
                u.needs_decision = u.combat.behavior == Behavior::Routing
                    && ((u.nav.goal.is_some() && !planned) || awaiting);
                u.nav.fallback_threat = if fallback.is_some() && fallback == old_fallback {
                    u.nav.fallback_threat
                } else if fallback.is_some() {
                    u.perception.primary().map(|m| m.position)
                } else {
                    None
                };
            }
        }
        timer.mark_decisions();
        crate::movement::execute_with(
            &mut self.units,
            terrain,
            &mut self.scratch,
            &mut self.threats_buf,
            self.tick,
            self.formations.speed_multipliers(),
            &mut self.moved,
        );
        timer.mark_movement();
        let tick = self.tick;
        self.recent_impacts
            .retain(|event| event.tick.saturating_add(IMPACT_RETENTION_TICKS) > tick);
        let pads = self.morale.pads();
        let formations = self.formations.enabled().then_some(&mut self.formations);
        crate::combat::execute_with_context(
            &mut self.units,
            &mut self.spatial,
            terrain,
            &mut self.rng,
            self.tick,
            &self.pre_observations,
            &self.moved,
            &mut self.post_observations,
            &mut self.sight_marks,
            &mut self.recent_impacts,
            pads,
            Some(&mut self.morale),
            self.melee_radius,
            formations,
            timer,
        );
        if self.recent_impacts.len() > MAX_RECENT_IMPACTS {
            let excess = self.recent_impacts.len() - MAX_RECENT_IMPACTS;
            self.recent_impacts.drain(..excess);
        }
        self.objectives.step(
            &self.scenario,
            &self.units,
            terrain,
            &self.post_observations,
        );
        self.result =
            crate::results::evaluate(&self.scenario, &self.units, &self.objectives, self.tick);
        timer.mark_results();
    }
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot_for_viewer(&Viewer::AllSeeing)
    }
    /// Presentation-only filtered snapshot for `viewer` (ADR 0011, Phase 12).
    /// Omits unseen enemies, clears hostile units' private contact memories, computes deduplicated
    /// `viewer_contacts`, and omits `origin` on impacts whose shooter is unseen.
    pub fn snapshot_for_viewer(&self, viewer: &Viewer) -> Snapshot {
        let terrain = self.terrain.view(&self.scenario.map);
        let vis = crate::fog::ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            terrain,
            self.tick,
            viewer,
        );
        let units = crate::snapshot::build_unit_snapshots(
            &self.units,
            &self.scenario.map,
            &self.terrain,
            terrain,
            self.tick,
            &vis,
        );
        let impacts = vis.filter_impacts(&self.recent_impacts, &self.units);
        let extra_contacts = if matches!(viewer, Viewer::Commander { .. }) {
            self.orders
                .intel()
                .map(|ci| ci.viewer_contacts(self.tick))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let viewer_contacts =
            vis.viewer_contacts_with_extra(&self.units, self.tick, &extra_contacts);
        let groups = self.group_snapshots_for_viewer(viewer);
        let objectives = self.objectives.snapshots_for_viewer(
            viewer,
            &vis,
            &self.units,
            terrain,
            self.orders.intel(),
        );
        let officer = self.orders.snapshot(&self.units);
        Snapshot {
            tick: self.tick,
            elapsed: self.tick as f64 * crate::definitions::STEP,
            units,
            result: self.result.clone(),
            impacts,
            viewer_contacts,
            groups,
            objectives,
            officer,
        }
    }
}

#[cfg(test)]
#[path = "battle_tests.rs"]
mod tests;
