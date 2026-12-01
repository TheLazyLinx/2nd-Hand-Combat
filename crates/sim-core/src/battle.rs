//! Top-level simulation state machine: orchestrates fixed-step sustainment, perception,
//! morale (ADR 0014), staggered tactical decisions behind the morale gate, movement, combat, and
//! victory evaluation.

use crate::{
    decisions,
    definitions::TUNING,
    morale::{self, MoraleSystem},
    navigation::SearchScratch,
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
        vis.viewer_contacts(&self.units, self.tick)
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
            &mut self.moved,
        );
        timer.mark_movement();
        let tick = self.tick;
        self.recent_impacts
            .retain(|event| event.tick.saturating_add(IMPACT_RETENTION_TICKS) > tick);
        let pads = self.morale.pads();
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
            timer,
        );
        if self.recent_impacts.len() > MAX_RECENT_IMPACTS {
            let excess = self.recent_impacts.len() - MAX_RECENT_IMPACTS;
            self.recent_impacts.drain(..excess);
        }
        self.result = crate::results::evaluate(&self.scenario, &self.units, self.tick);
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
        let units = self
            .units
            .iter()
            .enumerate()
            .filter(|(idx, _)| vis.is_index_visible(*idx))
            .map(|(idx, u)| {
                let hide_private = !vis.is_viewer_unit(idx);
                UnitSnapshot {
                    id: u.placement.id,
                    faction: u.placement.faction,
                    position: u.nav.position,
                    hp: u.vitals.hp,
                    behavior: u.combat.behavior.clone(),
                    target_id: if hide_private {
                        None
                    } else {
                        u.perception.target
                    },
                    shots_fired: u.combat.shots,
                    inventory: u.inventory.snapshot(),
                    sustainment: Sustainment {
                        nutrition: u.sustainment.nutrition,
                        hydration: u.sustainment.hydration,
                        needs_factor: u.needs_factor(),
                        nutrition_shortage: crate::sustainment::shortage(u.sustainment.nutrition),
                        hydration_shortage: crate::sustainment::shortage(u.sustainment.hydration),
                    },
                    mobility_factor: u.inventory.load_factor() * u.needs_factor(),
                    contacts: if hide_private {
                        Vec::new()
                    } else {
                        u.perception.contacts_snapshot(self.tick)
                    },
                    morale: if hide_private {
                        None
                    } else {
                        u.morale.as_ref().map(|m| m.snapshot())
                    },
                    weapon: if hide_private {
                        None
                    } else {
                        u.weapon_status_snapshot(self.tick)
                    },
                    terrain: TerrainStatus {
                        surface: crate::map::surface(&self.scenario.map, u.nav.position),
                        elevation: self
                            .terrain
                            .ground_height(&self.scenario.map, u.nav.position),
                        movement_multiplier: u.nav.movement_multiplier,
                        revealed: self.tick < u.combat.revealed_until,
                        protection: if hide_private {
                            None
                        } else {
                            u.perception
                                .target
                                .and_then(|id| {
                                    crate::compact_snapshot::find_living_unit_by_id(&self.units, id)
                                })
                                .map(|other| {
                                    1.0 - crate::map::shot_fraction_t(
                                        terrain,
                                        other.nav.position,
                                        u.nav.position,
                                        other.def,
                                        u.def,
                                    )
                                })
                        },
                    },
                }
            })
            .collect();
        let impacts = vis.filter_impacts(&self.recent_impacts, &self.units);
        let viewer_contacts = vis.viewer_contacts(&self.units, self.tick);
        Snapshot {
            tick: self.tick,
            elapsed: self.tick as f64 * crate::definitions::STEP,
            units,
            result: self.result.clone(),
            impacts,
            viewer_contacts,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::default_factions;

    fn placement(id: u32, faction: u32, position: Point) -> UnitPlacement {
        UnitPlacement {
            id,
            faction,
            definition_id: "infantry".into(),
            position,
            doctrine: Doctrine {
                engagement_distance: 8.0,
                fallback_hp: 0.0,
                position_preference: PositionPreference::Balanced,
                route_preference: RoutePreference::Fastest,
                grenades: GrenadeDoctrine::default(),
                medical: MedicalDoctrine::default(),
                out_of_ammo_behavior: OutOfAmmoBehavior::default(),
                fire_while_moving: false,
                mission: Mission::Patrol,
                charge_distance: 0.0,
                bayonet: BayonetPolicy::OnCharge,
                max_shooters_per_target: 0,
            }
            .into(),
            group: None,
            loadout: None,
        }
    }

    #[test]
    fn last_seen_is_individual_and_expires_without_hidden_updates() {
        let mut map = ArenaMap::flat(32, 20);
        map.obstacles.push(Obstacle {
            x: 5,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
        // Isolate unit 3 behind a full wall so unit 1 only sees unit 2 initially.
        map.obstacles.push(Obstacle {
            x: 15,
            y: 0,
            width: 1,
            height: 20,
            height_metres: 2.5,
        });
        let scenario = Scenario {
            map,
            seed: 1,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![
                placement(1, 0, Point { x: 3.5, y: 5.5 }),
                placement(2, 1, Point { x: 4.5, y: 5.5 }),
                placement(3, 1, Point { x: 30.5, y: 18.5 }),
            ],
            time_limit: Some(180.0),
        };
        let mut battle = Battle::new(scenario).unwrap();
        battle.step();
        battle.units[1].nav.position = Point { x: 6.5, y: 5.5 };
        battle.units[1].vitals.hp = 0.0;
        battle.step();
        assert_eq!(battle.snapshot().units[0].target_id, None);
        assert_eq!(
            battle.units[0].perception.primary().unwrap().position,
            Point { x: 4.5, y: 5.5 }
        );
        for _ in 0..201 {
            battle.step();
        }
        assert!(battle.units[0].perception.primary().is_none());
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
    }

    fn test_battle() -> Battle {
        let mut map = ArenaMap::flat(32, 20);
        map.patrol = vec![Point { x: 12.5, y: 10.5 }];
        // Wall isolates the two sides at start so tests explicitly control contact.
        map.obstacles.push(Obstacle {
            x: 16,
            y: 0,
            width: 1,
            height: 20,
            height_metres: 2.5,
        });
        Battle::new(Scenario {
            map,
            seed: 1,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![
                placement(1, 0, Point { x: 2.5, y: 10.5 }),
                placement(2, 1, Point { x: 28.5, y: 10.5 }),
            ],
            time_limit: Some(180.0),
        })
        .unwrap()
    }

    #[test]
    fn new_sighting_interrupts_patrol_on_the_next_tick() {
        let mut battle = test_battle();
        // Advance past first-decision stagger so patrol and immediate sighting interrupts run on single ticks.
        battle.tick = 20;
        battle.step();
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
        battle.units[1].nav.position = Point { x: 8.5, y: 10.5 };
        battle.step();
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::Engaging);
        assert_eq!(battle.snapshot().units[0].shots_fired, 1);
    }

    #[test]
    fn threshold_crossing_interrupts_engagement() {
        let mut battle = test_battle();
        battle.tick = 20;
        battle.units[1].nav.position = Point { x: 8.5, y: 10.5 };
        battle.units[0].vitals.hp = 80.0;
        battle.units[0].doctrine.fallback_hp = 30.0;
        battle.step();
        assert_eq!(
            battle.snapshot().units[0].hp,
            80.0 - crate::definitions::DAMAGE
        );
        battle.step();
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::FallingBack);
    }

    #[test]
    fn fallback_reconsiders_when_threat_moves_across_unit() {
        let mut battle = test_battle();
        battle.tick = 20;
        battle.units[0].nav.position = Point { x: 10.5, y: 10.5 };
        battle.units[1].nav.position = Point { x: 14.5, y: 10.5 };
        battle.units[0].doctrine.fallback_hp = 100.0;
        battle.step();
        assert!(battle.units[0].nav.goal.unwrap().x < 10.5);
        battle.units[1].nav.position = Point { x: 5.5, y: 10.5 };
        for _ in 0..10 {
            battle.step();
        }
        assert!(battle.units[0].nav.goal.unwrap().x > battle.units[0].nav.position.x);
    }

    #[test]
    fn simultaneous_damage_takes_priority_over_final_tick_timeout() {
        let mut battle = test_battle();
        battle.scenario.time_limit = Some(2.0);
        battle.tick = 39;
        battle.units[0].nav.position = Point { x: 3.5, y: 10.5 };
        battle.units[1].nav.position = Point { x: 7.5, y: 10.5 };
        battle.units[0].vitals.hp = crate::definitions::DAMAGE;
        battle.units[1].vitals.hp = crate::definitions::DAMAGE;
        battle.step();
        let result = battle.snapshot().result.unwrap();
        assert_eq!(result.reason, ResultReason::SimultaneousElimination);
        assert_eq!(result.winner, None);
        assert_eq!(result.factions.iter().map(|f| f.casualties).sum::<u32>(), 2);
    }

    #[test]
    fn all_seen_threats_retain_individual_last_positions_until_expiry() {
        let map = ArenaMap::flat(32, 20);
        let mut battle = Battle::new(Scenario {
            map,
            seed: 1,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![
                placement(1, 0, Point { x: 2.5, y: 5.5 }),
                placement(2, 1, Point { x: 6.5, y: 5.5 }),
                placement(3, 1, Point { x: 7.5, y: 7.5 }),
            ],
            time_limit: Some(180.0),
        })
        .unwrap();
        // Keep units stationary so only observation changes drive this regression.
        for u in &mut battle.units {
            u.doctrine.fallback_hp = 100.0;
        }
        battle.step();
        assert_eq!(battle.units[0].perception.threats().len(), 2);
        let last_seen = battle.units[0]
            .perception
            .threats()
            .iter()
            .find(|m| m.id == 2)
            .unwrap()
            .position;
        battle.scenario.map.obstacles.push(Obstacle {
            x: 8,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
        battle.units[1].nav.position = Point { x: 9.5, y: 5.5 };
        battle.units[0].nav.position = Point { x: 2.5, y: 5.5 };
        battle.units[2].nav.position = Point { x: 7.5, y: 7.5 };
        battle.step();
        assert_eq!(battle.units[0].perception.target, Some(3));
        assert_eq!(battle.units[0].perception.threats().len(), 2);
        assert_eq!(
            battle.units[0]
                .perception
                .threats()
                .iter()
                .find(|m| m.id == 2)
                .unwrap()
                .position,
            last_seen
        );
        // Advancing time while the enemy remains hidden must expire that contact.
        battle.tick = 202;
        battle.units[0].nav.position = Point { x: 2.5, y: 5.5 };
        battle.step();
        assert!(battle.units[0]
            .perception
            .threats()
            .iter()
            .all(|m| m.id != 2));
    }

    #[test]
    fn long_battle_consumes_supplies_repeatably_then_terminal_state_freezes() {
        let mut battle = test_battle();
        assert!(battle
            .snapshot()
            .units
            .iter()
            .all(|unit| unit.terrain.movement_multiplier == 0.0));
        battle.scenario.map.patrol.clear();
        battle.scenario.time_limit = Some(200.0);
        let mut replay = Battle::new(battle.scenario.clone()).unwrap();
        for _ in 0..4000 {
            battle.step();
            replay.step();
        }
        let terminal = battle.snapshot();
        assert_eq!(terminal, replay.snapshot());
        assert_eq!(
            terminal.result.as_ref().unwrap().reason,
            ResultReason::Timeout
        );
        for unit in &terminal.units {
            assert_eq!(unit.hp, 100.0);
            assert_eq!(unit.shots_fired, 0);
            // Starts at 10,080 g / 6,925 mL (after filling 5-round clip), then consumes 2 rations + 2 waters.
            assert_eq!(unit.inventory.weight_grams, 8080);
            assert_eq!(unit.inventory.stowed_volume_ml, 4325);
            assert_eq!(unit.sustainment.hydration, 0.0);
            assert!((unit.sustainment.nutrition - 80.0).abs() < 1e-7);
            assert!(unit.sustainment.hydration_shortage);
            assert!((unit.mobility_factor - 0.6418125).abs() < 1e-7);
            for id in ["ration", "water"] {
                assert_eq!(
                    unit.inventory
                        .uses
                        .iter()
                        .find(|used| used.item_id == id)
                        .unwrap()
                        .count,
                    2
                );
            }
        }
        for _ in 0..20 {
            battle.step();
        }
        assert_eq!(battle.snapshot(), terminal);
    }

    #[test]
    fn unreachable_memory_returns_unit_to_patrol_in_battle() {
        let mut battle = test_battle();
        battle.tick = 20;
        battle.units[0]
            .perception
            .remember_for_test(Point { x: 20.5, y: 10.5 }, 0);
        battle.step();
        assert!(battle.units[0].perception.primary().unwrap().investigated);
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
        assert!(battle.snapshot().units[0].position.x > 2.5);
    }

    #[test]
    fn short_range_weapon_closes_to_weapon_range_and_fires() {
        let map = ArenaMap::flat(20, 8);
        let mut shooter = placement(1, 0, Point { x: 2.5, y: 4.5 });
        shooter.doctrine.engagement_distance = Some(10.0);
        shooter.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
        shooter.doctrine.medical.as_mut().unwrap().policy = MedicalPolicy::Never;
        shooter.loadout = Some(UnitLoadout::Inline {
            entries: vec![
                LoadoutEntry {
                    item_id: "test-carbine".into(),
                    quantity: 1,
                },
                LoadoutEntry {
                    item_id: "rifle-ammo".into(),
                    quantity: 30,
                },
            ],
        });
        let mut target = placement(2, 1, Point { x: 11.5, y: 4.5 });
        target.doctrine.engagement_distance = Some(12.0);
        target.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
        target.doctrine.medical.as_mut().unwrap().policy = MedicalPolicy::Never;
        // Unarmed target holds position so we isolate shooter approach distance.
        target.loadout = Some(UnitLoadout::Inline { entries: vec![] });

        let mut battle = Battle::new(Scenario {
            map,
            seed: 1,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![shooter, target],
            time_limit: Some(60.0),
        })
        .unwrap();

        // Step past first-decision stagger (up to 20 ticks).
        for _ in 0..20 {
            battle.step();
            if battle.snapshot().units[0].behavior == Behavior::Advancing {
                break;
            }
        }
        // Distance is 9.0 m (< doctrine 10.0 m, > test-carbine 5.0 m): must advance, not hold!
        assert_eq!(battle.snapshot().units[0].behavior, Behavior::Advancing);
        assert_eq!(battle.snapshot().units[0].shots_fired, 0);

        let mut fired_distance = None;
        for _ in 0..200 {
            battle.step();
            let snap = battle.snapshot();
            if snap.units[0].shots_fired > 0 {
                fired_distance = Some(snap.units[0].position.distance(snap.units[1].position));
                break;
            }
        }
        let dist = fired_distance.expect("short-range unit should close and fire");
        assert!(
            dist <= 5.0 + 1e-6,
            "short-range weapon must close within 5.0 m range before firing, got {dist}"
        );
    }

    #[test]
    fn unit_definition_speed_controls_movement_and_routing_arrival() {
        let mut map = ArenaMap::flat(36, 8);
        map.obstacles.push(Obstacle {
            x: 8,
            y: 2,
            width: 1,
            height: 4,
            height_metres: 2.4,
        });
        // Isolate the opposing unit so patrol movement is never interrupted by combat.
        map.obstacles.push(Obstacle {
            x: 32,
            y: 0,
            width: 1,
            height: 8,
            height_metres: 2.4,
        });
        map.patrol = vec![Point { x: 14.5, y: 4.5 }];
        let equal_loadout = Some(UnitLoadout::Inline {
            entries: vec![LoadoutEntry {
                item_id: "water".into(),
                quantity: 1,
            }],
        });

        let run_arrival_ticks = |definition_id: &str| -> u32 {
            let mut mover = placement(1, 0, Point { x: 2.5, y: 4.5 });
            mover.definition_id = definition_id.into();
            mover.loadout = equal_loadout.clone();
            // Place the opposing unit behind the wall at x=32 so movement is isolated.
            let mut distant_foe = placement(2, 1, Point { x: 34.5, y: 4.5 });
            distant_foe.loadout = equal_loadout.clone();
            let mut battle = Battle::new(Scenario {
                map: map.clone(),
                seed: 1,
                factions: default_factions(),
                groups: vec![],
                loadouts: vec![],
                units: vec![mover, distant_foe],
                time_limit: Some(180.0),
            })
            .unwrap();
            battle.units[0].nav.patrol_index = 0;
            for tick in 1..=600 {
                battle.step();
                if battle.units[0]
                    .nav
                    .position
                    .distance(Point { x: 14.5, y: 4.5 })
                    < 0.5
                {
                    return tick;
                }
            }
            panic!("{definition_id} failed to reach patrol waypoint in 600 ticks");
        };

        let infantry_ticks = run_arrival_ticks("infantry");
        let scout_ticks = run_arrival_ticks("test-scout");
        assert!(
            scout_ticks * 2 <= infantry_ticks + 4,
            "4 m/s test-scout ({scout_ticks} ticks) should arrive at least twice as fast as 1.4 m/s infantry ({infantry_ticks} ticks)"
        );
    }

    #[test]
    fn unit_definition_eye_height_and_spotting_range_control_sight_and_fire() {
        // 1.8 m wall blocks infantry (eye 1.6 m, muzzle 1.4 m) but not test-scout (eye 2.2 m, muzzle 2.0 m).
        let mut wall_map = ArenaMap::flat(14, 6);
        wall_map.obstacles.push(Obstacle {
            x: 6,
            y: 2,
            width: 1,
            height: 2,
            height_metres: 1.8,
        });
        let make_pair = |def_id: &str| {
            let mut a = placement(1, 0, Point { x: 4.5, y: 3.0 });
            let mut b = placement(2, 1, Point { x: 8.5, y: 3.0 });
            a.definition_id = def_id.into();
            b.definition_id = def_id.into();
            a.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
            b.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
            Battle::new(Scenario {
                map: wall_map.clone(),
                seed: 1,
                factions: default_factions(),
                groups: vec![],
                loadouts: vec![],
                units: vec![a, b],
                time_limit: Some(60.0),
            })
            .unwrap()
        };
        let mut inf_battle = make_pair("infantry");
        inf_battle.step();
        assert_eq!(inf_battle.snapshot().units[0].target_id, None);
        assert_eq!(inf_battle.snapshot().units[0].shots_fired, 0);

        let mut scout_battle = make_pair("test-scout");
        scout_battle.step();
        assert_eq!(scout_battle.snapshot().units[0].target_id, Some(2));
        assert_eq!(scout_battle.snapshot().units[0].shots_fired, 1);

        // Open ground at 25.0 m: beyond test-scout spotting_range (18.0 m), inside infantry spotting_range (300.0 m).
        let open_map = ArenaMap::flat(32, 6);
        let mut scout = placement(1, 0, Point { x: 2.5, y: 3.0 });
        scout.definition_id = "test-scout".into();
        let inf = placement(2, 1, Point { x: 27.5, y: 3.0 });
        let mut range_battle = Battle::new(Scenario {
            map: open_map,
            seed: 1,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![scout, inf],
            time_limit: Some(60.0),
        })
        .unwrap();
        range_battle.step();
        let snap = range_battle.snapshot();
        assert_eq!(snap.units[0].target_id, None);
        assert_eq!(snap.units[1].target_id, Some(1));
    }
}
