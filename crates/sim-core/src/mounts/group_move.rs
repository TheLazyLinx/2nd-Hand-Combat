//! Group movement orders that carry the squad's heavy MG (ADR 0022 §7).
//!
//! Owns the mapping from group `OrderPayload`s onto the group's mounts (relocate with the squad,
//! stay, set up in place) and the squad pacing that keeps riflemen with a relocating gun.
//!
//! Invariants:
//! - Only mounts whose `assigned_group` is the ordered group are affected; single-mount
//!   `RelocateEmplaced` orders never pace the squad.
//! - A cancelled or held gun is never left stranded `Packed`: it sets up where it stands.
//! - Every manoeuvre order to the squad ends the gun's fire on a zone, as it does the riflemen's.
//! - Moving with the squad never locks the gun's facing, and releases a lock from an earlier order:
//!   once set up, the crew turns it onto the enemies it sees.
//! - Pure state updates: no RNG, no reads of enemy state.

use super::{crew::normalize_angle, MountRuntime};
use crate::{types::*, unit::Unit};

/// Riflemen may lead their relocating gun toward the destination by at most this many metres
/// before waiting for it (provisional, ADR 0022 §7).
pub(super) const PACE_LEAD_M: f64 = 6.0;

/// Applies a group order to one mount owned by the ordered group.
pub(super) fn apply_group_order(m: &mut MountRuntime, payload: OrderPayload) {
    if payload.is_maneuver() || payload == OrderPayload::CancelOrder {
        m.left_by_order = matches!(payload, OrderPayload::FallBackRally { .. });
    }
    match payload {
        OrderPayload::MoveAdvance { destination, .. }
        | OrderPayload::Hold {
            position: Some(destination),
        } => {
            let bearing = (destination.y - m.position.y).atan2(destination.x - m.position.x);
            m.relocate_order = Some((destination, normalize_angle(bearing)));
            m.relocate_with_group = true;
            m.orient_order = None;
            m.beaten_zone_order = None;
            m.locked_facing = false;
        }
        OrderPayload::Hold { position: None } => {
            m.beaten_zone_order = None;
            set_up_in_place(m);
        }
        OrderPayload::AssaultCharge { .. } | OrderPayload::FallBackRally { .. } => {
            m.beaten_zone_order = None;
        }
        OrderPayload::CancelOrder => {
            m.beaten_zone_order = None;
            m.orient_order = None;
            m.locked_facing = false;
            set_up_in_place(m);
        }
        _ => {}
    }
}

/// Stops any relocation; a packed or packing gun sets up at its current position and facing.
fn set_up_in_place(m: &mut MountRuntime) {
    m.relocate_with_group = false;
    m.relocate_order = match m.state.kind() {
        MountStateKind::Packed | MountStateKind::Packing => Some((m.position, m.facing_rad)),
        _ => None,
    };
}

/// Keeps non-crew members of a group with their relocating gun: they wait while more than
/// `PACE_LEAD_M` closer to the destination than the gun, and move no faster than the gun's drag
/// speed while it is being dragged. Runs after crew drag multipliers are written.
pub(super) fn pace_squads(
    mounts: &[MountRuntime],
    units: &[Unit],
    unit_crewing: &[Option<usize>],
    unit_speed_mult: &mut [f64],
) {
    for m in mounts {
        let (Some(gid), Some((dest, _)), true) =
            (m.assigned_group, m.relocate_order, m.relocate_with_group)
        else {
            continue;
        };
        let gun_left = m.position.distance(dest);
        let dragging = m.state.kind() == MountStateKind::Packed;
        let drag_mult = m.gunner.map_or(1.0, |g| unit_speed_mult[g]);
        for (idx, u) in units.iter().enumerate() {
            if u.placement.group != Some(gid) || unit_crewing[idx].is_some() || !u.can_act() {
                continue;
            }
            let lead = gun_left - u.nav.position.distance(dest);
            unit_speed_mult[idx] = if lead > PACE_LEAD_M {
                0.0
            } else if dragging {
                unit_speed_mult[idx].min(drag_mult)
            } else {
                unit_speed_mult[idx]
            };
        }
    }
}

#[cfg(test)]
#[path = "group_move_tests.rs"]
mod tests;
