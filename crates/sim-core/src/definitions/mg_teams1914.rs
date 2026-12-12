//! Shared builders for 1914 heavy-MG positions in the built-in presets (*La Ferté Ridge*,
//! *Château-Bois Counterattack*): a five-man team (ADR 0029) and the emplaced gun it serves.
//!
//! Invariant: an emplaced gun built here starts `Emplaced`, held by its faction, assigned to its
//! crew group, and ranged in on its own sector only (ADR 0026 §4a).

use crate::types::*;

#[expect(
    clippy::too_many_arguments,
    reason = "one positional call per gun team keeps the order of battle readable"
)]
/// A five-man team (`team` lists its roles leader first, as `ww1::DE_MG_TEAM`) under `parent`,
/// led by its first man. The gunner lies on the gun; loader and number three at their crew spots
/// 0.9 m behind it (`behind_x` gives the rear's sign and scale) and 0.8 m to either side; the
/// leader and number four a little further back, all within reach to pass ammunition.
pub(super) fn mg_team(
    faction: u32,
    group_id: u32,
    parent: u32,
    first_id: u32,
    name: &str,
    team: &[&str; 5],
    at: Point,
    behind_x: f64,
) -> (GroupDefinition, Vec<UnitPlacement>) {
    let back = behind_x.abs().max(1e-6);
    let crew_spot = 0.9 * behind_x / back;
    let spots = [
        (2.0 * crew_spot, -1.6),
        (0.0, 0.0),
        (crew_spot, 0.8),
        (crew_spot, -0.8),
        (2.6 * crew_spot, 0.0),
    ];
    let units: Vec<UnitPlacement> = spots
        .iter()
        .zip(team)
        .enumerate()
        .map(|(k, (&(dx, dy), &def))| UnitPlacement {
            id: first_id + k as u32,
            faction,
            definition_id: def.into(),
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
