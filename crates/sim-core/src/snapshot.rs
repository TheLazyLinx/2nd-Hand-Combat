//! Viewer-filtered JSON `UnitSnapshot` assembly extracted from `battle.rs` (E13).
//!
//! Invariant: purely read-only projection of immutable battle state using `ViewerVisibility`.
//! A visible enemy's inventory, sustainment, and mobility are `None` (`shows_supply`), and so is
//! its HP when the player turned exact enemy health off (`shows_hp`).

use crate::{
    compact_snapshot,
    fog::ViewerVisibility,
    map, sustainment,
    terrain::{Terrain, TerrainCache},
    types::*,
    unit::Unit,
};

/// Viewer-gated live inspection bundle: contacts, morale, weapon status, and wound vitals.
pub type UnitInspection = (
    Vec<ContactSnapshot>,
    Option<MoraleSnapshot>,
    Option<WeaponStatusSnapshot>,
    Option<WoundSnapshot>,
);

pub(crate) fn build_unit_snapshots(
    units: &[Unit],
    map_data: &ArenaMap,
    terrain_cache: &TerrainCache,
    terrain: Terrain<'_>,
    tick: u32,
    vis: &ViewerVisibility,
) -> Vec<UnitSnapshot> {
    units
        .iter()
        .enumerate()
        .filter(|(idx, _)| vis.is_index_visible(*idx))
        .map(|(idx, u)| {
            let hide_private = !vis.is_viewer_unit(idx);
            let show_supply = vis.shows_supply(idx);
            UnitSnapshot {
                id: u.placement.id,
                faction: u.placement.faction,
                position: u.nav.position,
                hp: vis.shows_hp(idx).then_some(u.vitals.hp),
                behavior: u.combat.behavior.clone(),
                target_id: if hide_private {
                    None
                } else {
                    u.perception.target
                },
                shots_fired: u.combat.shots,
                inventory: show_supply.then(|| u.inventory.snapshot()),
                sustainment: show_supply.then(|| Sustainment {
                    nutrition: u.sustainment.nutrition,
                    hydration: u.sustainment.hydration,
                    needs_factor: u.needs_factor(),
                    nutrition_shortage: sustainment::shortage(u.sustainment.nutrition),
                    hydration_shortage: sustainment::shortage(u.sustainment.hydration),
                }),
                mobility_factor: show_supply.then(|| u.inventory.load_factor() * u.needs_factor()),
                contacts: if hide_private {
                    Vec::new()
                } else {
                    u.perception.contacts_snapshot(tick)
                },
                morale: if hide_private {
                    None
                } else {
                    u.morale.as_ref().map(|m| m.snapshot())
                },
                weapon: if hide_private {
                    None
                } else {
                    u.weapon_status_snapshot(tick)
                },
                vitals: if hide_private {
                    None
                } else {
                    u.wound_snapshot()
                },
                terrain: TerrainStatus {
                    surface: map::surface(map_data, u.nav.position),
                    elevation: terrain_cache.ground_height(map_data, u.nav.position),
                    movement_multiplier: u.nav.movement_multiplier,
                    revealed: tick < u.combat.revealed_until,
                    protection: if hide_private {
                        None
                    } else {
                        u.perception
                            .target
                            .and_then(|id| compact_snapshot::find_living_unit_by_id(units, id))
                            .map(|other| {
                                1.0 - map::shot_fraction_t(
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
        .collect()
}
