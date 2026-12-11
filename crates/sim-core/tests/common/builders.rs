//! Shared scenario builders for `sim-core` integration tests (remediation follow-up, C6). The
//! in-crate tests have the same shapes in `src/test_builders.rs`, which integration tests cannot
//! see because it is `cfg(test)`.
//!
//! Invariant: each builder fills only the defaults every caller shares. A test states what it
//! changes with struct-update syntax (`Scenario { seed: 4, ..scenario(map, units) }`).

use sim_core::*;

pub fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A soldier of `definition_id` at `at`: no group, no doctrine overrides, his unit type's loadout.
pub fn soldier(id: u32, faction: u32, definition_id: &str, at: Point) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: definition_id.into(),
        position: at,
        ..Default::default()
    }
}

/// An `infantry` soldier at `(x, y)` in `group`, with no doctrine overrides.
pub fn unit(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        group,
        ..soldier(id, faction, "infantry", pt(x, y))
    }
}

/// Doctrine that keeps soldiers simple to observe: engage at 12 m from balanced positions by
/// the fastest route, and never fall back, throw grenades, treat wounds, or fire on the move.
pub fn passive_overrides() -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(12.0),
        fallback_hp: Some(0.0),
        position_preference: Some(PositionPreference::Balanced),
        route_preference: Some(RoutePreference::Fastest),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        fire_while_moving: Some(false),
        ..DoctrineOverrides::default()
    }
}

/// `unit` with `passive_overrides`.
pub fn passive_unit(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        doctrine: passive_overrides(),
        ..unit(id, faction, x, y, group)
    }
}

/// A group with no doctrine overrides and no standing plan.
pub fn group(
    id: u32,
    name: &str,
    faction: u32,
    parent: Option<u32>,
    leader: Option<u32>,
) -> GroupDefinition {
    GroupDefinition {
        id,
        name: name.into(),
        faction,
        parent,
        leader,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

/// `units` on `map` with seed 1, the default factions, no time limit, and nothing else.
pub fn scenario(map: ArenaMap, units: Vec<UnitPlacement>) -> Scenario {
    Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    }
}
