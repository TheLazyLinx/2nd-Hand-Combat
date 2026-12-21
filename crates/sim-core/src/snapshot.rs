//! Viewer-filtered JSON `UnitSnapshot` assembly extracted from `battle.rs` (E13), and the
//! inspected unit's `UnitContactsUpdate`. Both build terrain, supply and fieldwork through the
//! same helpers, so the inspector and the JSON snapshot agree.
//!
//! Invariant: purely read-only projection of immutable battle state using `ViewerVisibility`.
//! A visible enemy's inventory, sustainment, and mobility are `None` (`shows_supply`), and so is
//! its HP when the player turned exact enemy health off (`shows_hp`). A soldier of the Officer Mode
//! commander's own side out of his sight is read as last reported (`ViewerVisibility::shown`).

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

/// What the viewer may see of the ground under `u`, soldier `idx` as shown to it: protection only
/// for its own units.
fn terrain_status(
    units: &[Unit],
    (idx, u): (usize, &Unit),
    terrain: Terrain<'_>,
    tick: u32,
    vis: &ViewerVisibility,
) -> TerrainStatus {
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

/// `(sustainment, mobility factor)` of `u`, soldier `idx` as shown to the viewer; both `None` when
/// its supply is withheld.
fn supply_status(
    (idx, u): (usize, &Unit),
    vis: &ViewerVisibility,
) -> (Option<Sustainment>, Option<f64>) {
    if !vis.shows_supply(idx) {
        return (None, None);
    }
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
    let (u, _) = vis.shown(units, idx, tick)?;
    let private = vis.is_viewer_unit(idx);
    let (sustainment, mobility_factor) = supply_status((idx, u), vis);
    Some(UnitContactsUpdate {
        unit_id: u.placement.id,
        contacts: if private {
            u.perception.contacts_snapshot(tick)
        } else {
            Vec::new()
        },
        terrain: terrain_status(units, (idx, u), terrain, tick, vis),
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
    (0..units.len())
        .filter_map(|idx| vis.shown(units, idx, tick).map(|(u, _)| (idx, u)))
        .map(|(idx, u)| {
            let hide_private = !vis.is_viewer_unit(idx);
            let show_supply = vis.shows_supply(idx);
            let (sustainment, mobility_factor) = supply_status((idx, u), vis);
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
                terrain: terrain_status(units, (idx, u), terrain, tick, vis),
            }
        })
        .collect()
}
