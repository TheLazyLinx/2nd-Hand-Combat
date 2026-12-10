//! Shared builders for 1914 heavy-MG positions in the built-in presets (*La Ferté Ridge*,
//! *Château-Bois Counterattack*): a three-man crew squad and the emplaced gun it serves.
//!
//! Invariant: an emplaced gun built here starts `Emplaced`, held by its faction, assigned to its
//! crew group, and ranged in on its own sector only (ADR 0026 §4a).

use crate::types::*;

#[expect(
    clippy::too_many_arguments,
    reason = "one positional call per gun team keeps the order of battle readable"
)]
/// A three-man crew squad (leader on the gun, two behind at `behind_x`) under `parent`.
pub(super) fn mg_team(
    faction: u32,
    group_id: u32,
    parent: u32,
    first_id: u32,
    name: &str,
    crew: &str,
    at: Point,
    behind_x: f64,
) -> (GroupDefinition, Vec<UnitPlacement>) {
    let units: Vec<UnitPlacement> = [(0.0, 0.0), (behind_x, -1.0), (behind_x, 1.0)]
        .iter()
        .enumerate()
        .map(|(k, &(dx, dy))| UnitPlacement {
            id: first_id + k as u32,
            faction,
            definition_id: crew.into(),
            position: Point {
                x: at.x + dx,
                y: at.y + dy,
            },
            group: Some(group_id),
            ..Default::default()
        })
        .collect();
    let group = GroupDefinition {
        id: group_id,
        name: name.into(),
        faction,
        parent: Some(parent),
        leader: Some(first_id),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..DoctrineOverrides::default()
        },
        standing_plan: None,
    };
    (group, units)
}

/// An emplaced heavy MG held and crewed from the start.
pub(super) fn emplaced(
    id: u32,
    definition: &str,
    at: Point,
    facing_rad: f64,
    faction: u32,
    group: u32,
    ammo: u32,
) -> EmplacedWeaponPlacement {
    EmplacedWeaponPlacement {
        id,
        definition_id: definition.into(),
        position: at,
        facing_rad,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(faction),
        ammo_rounds: ammo,
        assigned_group: Some(group),
        // Ranged in on its own sector (the arc around its placed facing) only (ADR 0026 §4a).
        ranged_in: Some(true),
    }
}
