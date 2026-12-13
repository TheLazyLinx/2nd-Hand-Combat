//! Viewer-filtered JSON `UnitSnapshot` assembly extracted from `battle.rs` (E13), and the
//! inspected unit's `UnitContactsUpdate`. Both build terrain, supply and fieldwork through the
//! same helpers, so the inspector and the JSON snapshot agree.
//!
//! Invariant: purely read-only projection of immutable battle state using `ViewerVisibility`.
//! A visible enemy's inventory, sustainment, and mobility are `None` (`shows_supply`), and so is
//! its HP when the player turned exact enemy health off (`shows_hp`).

use crate::{
    compact_snapshot, fog::ViewerVisibility, map, sustainment, terrain::Terrain, types::*,
    unit::Unit,
};

/// A soldier's field dressing, else his digging, else the finished scrape he lies in (ADR 0031).
fn fieldwork(u: &Unit, tick: u32) -> Option<FieldworkSnapshot> {
    if let Some(dressing) = u.combat.dressing {
        let total = crate::wounds::dressing::dressing_ticks(u).max(1);
        let left = dressing.done_tick.saturating_sub(tick).min(total);
        return Some(FieldworkSnapshot {
            task: if dressing.patient.is_some() {
                FieldworkTask::DressingComrade
            } else {
                FieldworkTask::DressingOwnWound
            },
            progress: 1.0 - f64::from(left) / f64::from(total),
            remaining_seconds: Some(f64::from(left) * crate::definitions::STEP),
        });
    }
    let (task, progress) = match (u.combat.digging, u.combat.scrape) {
        (Some(done), _) if done < 1.0 => (FieldworkTask::Digging, done),
        // Finished this tick, he takes the cover up after the next movement.
        (Some(_), _) | (None, Some(_)) => (FieldworkTask::InScrape, 1.0),
        (None, None) => return None,
    };
    Some(FieldworkSnapshot {
        task,
        progress,
        remaining_seconds: None,
    })
}

/// What the viewer may see of the ground under `units[idx]`: protection only for its own units.
pub(crate) fn terrain_status(
    units: &[Unit],
    idx: usize,
    terrain: Terrain<'_>,
    tick: u32,
    vis: &ViewerVisibility,
) -> TerrainStatus {
    let u = &units[idx];
    TerrainStatus {
        surface: map::surface(terrain.map, u.nav.position),
        elevation: terrain.cache.ground_height(terrain.map, u.nav.position),
        movement_multiplier: u.nav.movement_multiplier,
        revealed: tick < u.combat.revealed_until,
        protection: if vis.is_viewer_unit(idx) {
            u.perception
                .target
                .and_then(|id| compact_snapshot::find_living_unit_by_id(units, id))
                .map(|other| {
                    1.0 - map::shot_fraction_t(
                        terrain,
                        other.nav.position,
                        u.nav.position,
                        other.body(),
                        u.body(),
                    )
                })
        } else {
            None
        },
    }
}

/// `(sustainment, mobility factor)` of `units[idx]`, both `None` when its supply is withheld.
pub(crate) fn supply_status(
    units: &[Unit],
    idx: usize,
    vis: &ViewerVisibility,
) -> (Option<Sustainment>, Option<f64>) {
    if !vis.shows_supply(idx) {
        return (None, None);
    }
    let u = &units[idx];
    let sustainment = Sustainment {
        nutrition: u.sustainment.nutrition,
        hydration: u.sustainment.hydration,
        needs_factor: u.needs_factor(),
        nutrition_shortage: sustainment::shortage(u.sustainment.nutrition),
        hydration_shortage: sustainment::shortage(u.sustainment.hydration),
    };
    (
        Some(sustainment),
        Some(u.inventory.load_factor() * u.needs_factor()),
    )
}

/// The inspected unit's readout: terrain, supply, and, for the viewer's own units, contacts,
/// morale, weapon status, and wound vitals. `None` when the viewer cannot see it.
pub(crate) fn unit_inspection(
    units: &[Unit],
    idx: usize,
    terrain: Terrain<'_>,
    tick: u32,
    vis: &ViewerVisibility,
) -> Option<UnitContactsUpdate> {
    if !vis.is_index_visible(idx) {
        return None;
    }
    let u = &units[idx];
    let private = vis.is_viewer_unit(idx);
    let (sustainment, mobility_factor) = supply_status(units, idx, vis);
    Some(UnitContactsUpdate {
        unit_id: u.placement.id,
        contacts: if private {
            u.perception.contacts_snapshot(tick)
        } else {
            Vec::new()
        },
        terrain: terrain_status(units, idx, terrain, tick, vis),
        sustainment,
        mobility_factor,
        morale: u.morale.as_ref().filter(|_| private).map(|m| m.snapshot()),
        weapon: if private {
            u.weapon_status_snapshot(tick)
        } else {
            None
        },
        vitals: if private { u.wound_snapshot() } else { None },
        fieldwork: if private { fieldwork(u, tick) } else { None },
    })
}

pub(crate) fn build_unit_snapshots(
    units: &[Unit],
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
            let (sustainment, mobility_factor) = supply_status(units, idx, vis);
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
                sustainment,
                mobility_factor,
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
                fieldwork: if hide_private {
                    None
                } else {
                    fieldwork(u, tick)
                },
                terrain: terrain_status(units, idx, terrain, tick, vis),
            }
        })
        .collect()
}
