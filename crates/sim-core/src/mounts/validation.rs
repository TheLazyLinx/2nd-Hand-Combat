//! Scenario validation for emplaced crew-served weapons (ADR 0022 §2).
//!
//! Invariant: returns immediately with zero work when `scenario.emplaced_weapons.is_empty()`.

use std::collections::HashSet;

use super::spec::mount_spec;
use crate::types::*;

pub(crate) fn validate_emplaced_weapons(
    scenario: &Scenario,
    occupied: &[bool],
    add: &mut impl FnMut(IssueCode, String, Option<u32>),
) {
    if scenario.emplaced_weapons.is_empty() {
        return;
    }
    let mut seen_ids = HashSet::with_capacity(scenario.emplaced_weapons.len());
    let w = scenario.map.width as f64;
    let h = scenario.map.height as f64;
    let map_w = scenario.map.width as usize;

    for ew in &scenario.emplaced_weapons {
        let mut push = |code: IssueCode, message: String| {
            add(code, message, None);
        };

        if !seen_ids.insert(ew.id) {
            push(
                IssueCode::DuplicateEmplacedWeaponId,
                format!("Duplicate emplaced weapon ID {}.", ew.id),
            );
        }
        if mount_spec(&ew.definition_id).is_none() {
            push(
                IssueCode::UnknownEmplacedWeaponDefinition,
                format!(
                    "Emplaced weapon {} references unknown definition '{}'.",
                    ew.id, ew.definition_id
                ),
            );
        }
        if !ew.position.x.is_finite() || !ew.position.y.is_finite() || !ew.facing_rad.is_finite() {
            push(
                IssueCode::InvalidEmplacedWeapon,
                format!(
                    "Emplaced weapon {} has a non-finite position or facing.",
                    ew.id
                ),
            );
            continue;
        }
        if ew.position.x < 0.0 || ew.position.y < 0.0 || ew.position.x >= w || ew.position.y >= h {
            push(
                IssueCode::BlockedEmplacedWeapon,
                format!("Emplaced weapon {} lies outside the map bounds.", ew.id),
            );
        } else {
            let cx = ew.position.x.floor() as usize;
            let cy = ew.position.y.floor() as usize;
            if occupied.get(cy * map_w + cx).copied().unwrap_or(false) {
                push(
                    IssueCode::BlockedEmplacedWeapon,
                    format!(
                        "Emplaced weapon {} is placed inside a solid obstacle.",
                        ew.id
                    ),
                );
            }
        }
        if matches!(
            ew.initial_state,
            MountStateKind::Pivoting | MountStateKind::Packing | MountStateKind::SettingUp
        ) {
            push(
                IssueCode::InvalidEmplacedWeapon,
                format!(
                    "Emplaced weapon {} initial state must be Emplaced or Packed.",
                    ew.id
                ),
            );
        }
        if let Some(fid) = ew.initial_faction {
            if scenario.faction(fid).is_none() {
                push(
                    IssueCode::UnknownEmplacedWeaponFaction,
                    format!(
                        "Emplaced weapon {} references unknown faction {}.",
                        ew.id, fid
                    ),
                );
            }
        }
        if let Some(gid) = ew.assigned_group {
            match scenario.group(gid) {
                None => push(
                    IssueCode::UnknownEmplacedWeaponGroup,
                    format!(
                        "Emplaced weapon {} references unknown group {}.",
                        ew.id, gid
                    ),
                ),
                Some(g) => {
                    if let Some(fid) = ew.initial_faction {
                        if g.faction != fid {
                            push(
                                IssueCode::InvalidEmplacedWeapon,
                                format!(
                                    "Emplaced weapon {} faction {} does not match assigned group {} faction {}.",
                                    ew.id, fid, gid, g.faction
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
}
