//! Building a battle from its scenario: validation, soldiers, and every system at tick 0.
//!
//! Invariant: `assemble` is the only place a `Battle` is put together. A fresh battle (`new`) and
//! one fought by survivors (`resume.rs`) differ only in the soldiers they hand it.

use super::*;
use crate::validation::validate_scenario;

/// `Err` with every issue's message when `validation` failed.
pub(crate) fn accept(validation: &Validation) -> Result<(), String> {
    if validation.valid {
        return Ok(());
    }
    let messages: Vec<&str> = (validation.issues.iter())
        .map(|i| i.message.as_str())
        .collect();
    Err(messages.join(" "))
}

/// The scenario's soldiers as their placements describe them, in ID order.
pub(crate) fn place_units(scenario: &Scenario) -> Result<Vec<Unit>, String> {
    let mut units = Vec::with_capacity(scenario.units.len());
    for placement in &scenario.units {
        let (doctrine, _) = crate::groups::resolve_unit_doctrine(scenario, placement);
        units.push(Unit::from_placement(
            placement.clone(),
            doctrine,
            &scenario.loadouts,
        )?);
    }
    units.sort_by_key(|u| u.placement.id);
    Ok(units)
}

/// A man who starts fresh has fixed his bayonet or drawn his blade, if doctrine says so.
pub(super) fn ready_blades(unit: &mut Unit) {
    crate::melee::fix_at_start(unit);
    crate::melee::draw_at_start(unit);
}

impl Battle {
    pub fn new(scenario: Scenario) -> Result<Self, String> {
        accept(&validate_scenario(&scenario, true))?;
        let mut units = place_units(&scenario)?;
        units.iter_mut().for_each(ready_blades);
        Ok(Self::assemble(scenario, units))
    }

    /// A battle at tick 0 between `units`, the soldiers of a valid `scenario` in ID order.
    pub(super) fn assemble(scenario: Scenario, mut units: Vec<Unit>) -> Self {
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
        let mut leaders = super::leaders::LeaderLog::default();
        leaders.note(formations.leaders(&units));
        let mounts = crate::mounts::MountSystem::new(&scenario, units.len());
        let objectives = ObjectiveSystem::new(&scenario);
        let earthworks = crate::earthworks::EarthworkSystem::new(&units);
        let orders = OrderSystem::new(&scenario, &units);
        let unit_count = units.len();
        let faction_count = scenario.factions.len();
        Self {
            rng: scenario.seed as u64 + 1,
            sight_marks: perception::SightMarks::seeded(scenario.seed),
            scenario,
            terrain,
            delta: TerrainDelta::default(),
            spatial,
            scratch,
            pre_observations: vec![Vec::new(); unit_count],
            post_observations: vec![Vec::new(); unit_count],
            moved: vec![false; unit_count],
            recent_impacts: Vec::new(),
            shot_log: None,
            shot_tally: vec![Default::default(); faction_count],
            sharing,
            command_areas,
            morale,
            formations,
            leaders,
            mounts,
            earthworks,
            objectives,
            orders,
            melee_radius,
            units,
            tick: 0,
            stalemate: Default::default(),
            result: None,
        }
    }
}
