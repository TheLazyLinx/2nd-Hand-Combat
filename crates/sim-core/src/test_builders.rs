//! Shared `cfg(test)` builders for in-crate tests (remediation follow-up, C6): one soldier
//! placement, one scenario, and the holding soldier the Officer Mode tests place. Integration
//! tests cannot see `cfg(test)` items, so `tests/common` keeps its own copies of the same shapes.
//!
//! Invariant: each builder fills only the defaults every caller shares. A test states what it
//! changes with struct-update syntax (`Scenario { seed: 5, ..scenario(map, units) }`), so a
//! builder never changes what a test sets up behind its back.

use crate::{default_factions, types::*};

/// A soldier of `definition_id` at `at`: no group, no doctrine overrides, his unit type's loadout.
pub(crate) fn soldier(id: u32, faction: u32, definition_id: &str, at: Point) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: definition_id.into(),
        position: at,
        ..Default::default()
    }
}

/// A soldier told to hold his ground (`Mission::Hold`), optionally in `group`.
pub(crate) fn hold_soldier(
    id: u32,
    faction: u32,
    definition_id: &str,
    at: Point,
    group: Option<u32>,
) -> UnitPlacement {
    UnitPlacement {
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        group,
        ..soldier(id, faction, definition_id, at)
    }
}

/// `units` on `map` with seed 1, the default factions, no time limit, and nothing else.
pub(crate) fn scenario(map: ArenaMap, units: Vec<UnitPlacement>) -> Scenario {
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
