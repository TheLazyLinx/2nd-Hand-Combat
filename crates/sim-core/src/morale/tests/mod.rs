//! Native morale behaviour tests (ADR 0014, Sprint D Phase 14) using the `#[cfg(test)]`
//! `test-rifleman` spec. These live in-crate because test-only specs are not visible to the
//! `tests/` integration crates; viewer invariance and the no-leak invariant are covered here.
//!
//! - `suppression`: near misses, wall stops, dispersion modifiers, legacy neutrality.
//! - `states`: pinned/prone recovery, routing and flight, surrender, rout, leadership.
//! - `invariants`: no unseen-enemy leak, viewer invariance, compact morale byte.
//! - `casualties`: thresholded casualty shock with the 1914 spec.
//! - `routing`: routing search bounds (nearest threats only).
//! - `posture`: fire postures (ADR 0025) with the 1914 specs.

mod approach;
mod casualties;
mod invariants;
mod noise;
mod posture;
mod routing;
mod states;
mod suppression;

use super::MoraleState;
use crate::{
    ballistics::{self, NearMiss, ShotParams},
    battle::Battle,
    definitions::{default_factions, weapon_spec, STEP, WEAPON_RIFLE},
    dispersion,
    morale::{events, shooter_modifiers},
    spatial::SpatialGrid,
    terrain::TerrainCache,
    types::*,
    unit::Unit,
};

const RIFLEMAN: &str = "test-rifleman";

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn quiet_doctrine() -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(12.0),
        fallback_hp: Some(0.0),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        ..Default::default()
    }
}

fn soldier(id: u32, faction: u32, def: &str, p: Point, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: p,
        doctrine: quiet_doctrine(),
        group,
        loadout: None,
        ..Default::default()
    }
}

fn wall(x: u32, y: u32, width: u32, height: u32) -> Obstacle {
    Obstacle {
        x,
        y,
        width,
        height,
        height_metres: 2.4,
    }
}

/// Four full-height walls boxing in cell `(x, y)`: the unit inside can neither move, see out,
/// nor be seen.
fn box_around(map: &mut ArenaMap, x: u32, y: u32) {
    map.obstacles.push(wall(x - 1, y - 1, 3, 1));
    map.obstacles.push(wall(x - 1, y + 1, 3, 1));
    map.obstacles.push(wall(x - 1, y, 1, 1));
    map.obstacles.push(wall(x + 1, y, 1, 1));
}

fn scenario(
    map: ArenaMap,
    seed: u32,
    groups: Vec<GroupDefinition>,
    units: Vec<UnitPlacement>,
) -> Scenario {
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    }
}

fn unit_by_id(battle: &Battle, id: u32) -> &Unit {
    battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == id)
        .expect("unit exists")
}

fn morale_of(battle: &Battle, id: u32) -> &MoraleState {
    unit_by_id(battle, id)
        .morale
        .as_ref()
        .expect("morale-enabled unit")
}

fn with_morale(battle: &mut Battle, id: u32, f: impl FnOnce(&mut MoraleState)) {
    let unit = battle
        .units_mut_for_test()
        .iter_mut()
        .find(|u| u.placement.id == id)
        .expect("unit exists");
    f(unit.morale.as_mut().expect("morale-enabled unit"));
}

/// Traces one zero-dispersion shot and records its suppression, returning the near-miss list.
fn single_shot(
    units: &mut [Unit],
    map: &ArenaMap,
    aim: Point,
) -> (ballistics::ShotTrace, Vec<NearMiss>) {
    let cache = TerrainCache::without_neighbors(map);
    let terrain = cache.view(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut near = Vec::new();
    let mut rng = 7_u64;
    let pads = crate::combat::test_pads(units);
    let trace = ballistics::trace_shot(
        units,
        &spatial,
        terrain,
        ShotParams {
            shooter_idx: 0,
            aim_pos: aim,
            aim_height: 1.0,
            max_range: 40.0,
            sigma_rad: 0.0,
            suppression_pad: pads.shot,
        },
        &mut rng,
        &mut near,
    );
    events::record_shot(
        &mut crate::aim::FireContext {
            units,
            spatial: &spatial,
            terrain,
            rng: &mut rng,
            tick: 0,
            pads,
            near_misses: &mut near,
            suppression_scratch: &mut Vec::new(),
            hits: &mut Vec::new(),
            impacts: &mut Vec::new(),
        },
        0,
        &trace,
    );
    (trace, near)
}

fn rifleman(id: u32, faction: u32, p: Point) -> Unit {
    Unit::new(soldier(id, faction, RIFLEMAN, p, None))
}
