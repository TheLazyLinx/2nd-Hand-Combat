//! Which delivered orders reach which emplaced weapon, and what each does to it (ADR 0022 §6–§7).
//!
//! Invariants:
//! - A gun obeys an order that names it only when its own squad or one of its crew received it.
//! - Pure state updates: no RNG, no reads of enemy state.

use super::{crew, group_move, zone::ZoneWatch, MountRuntime, MountSystem};
use crate::{types::*, unit::Unit};

/// Who received a delivered order.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Receivers<'a> {
    /// The members of one squad.
    Squad(u32),
    /// The soldiers, by index, who heard an order called out nearby.
    Hearers(&'a [usize]),
}

impl Receivers<'_> {
    /// True for a squad order to the squad that owns the gun.
    fn owns(self, m: &MountRuntime) -> bool {
        matches!(self, Self::Squad(gid) if m.assigned_group == Some(gid))
    }

    fn reaches(self, m: &MountRuntime, units: &[Unit]) -> bool {
        let mut crew = m.gunner.iter().chain(&m.loader).chain(&m.crew);
        match self {
            Self::Squad(gid) => {
                self.owns(m) || crew.any(|&i| units[i].placement.group == Some(gid))
            }
            Self::Hearers(heard) => crew.any(|i| heard.contains(i)),
        }
    }
}

impl MountSystem {
    /// Applies a delivered order to the emplaced weapons it reaches: `OrientEmplaced` and
    /// `RelocateEmplaced` to the gun they name, and squad orders (`FireOnBeatenZone`, and movement
    /// through `group_move`) to the guns that squad owns.
    pub(crate) fn apply_order(
        &mut self,
        receivers: Receivers<'_>,
        units: &[Unit],
        faction: u32,
        payload: OrderPayload,
    ) {
        if !self.enabled {
            return;
        }
        for m in &mut self.mounts {
            if m.destroyed || m.faction.is_some_and(|f| f != faction) {
                continue;
            }
            // Every order to fire on an area starts it anew, one that repeats the last included.
            if matches!(payload, OrderPayload::FireOnBeatenZone { .. })
                && receivers.reaches(m, units)
            {
                m.zone_watch = ZoneWatch::default();
            }
            match payload {
                OrderPayload::OrientEmplaced {
                    mount_id,
                    target_point,
                } => {
                    if m.id == mount_id && receivers.reaches(m, units) {
                        let bearing =
                            (target_point.y - m.position.y).atan2(target_point.x - m.position.x);
                        m.orient_order = Some(crew::normalize_angle(bearing));
                        m.locked_facing = true;
                        m.beaten_zone_order = None;
                    }
                }
                OrderPayload::RelocateEmplaced {
                    mount_id,
                    destination,
                    facing_rad,
                } => {
                    if m.id == mount_id && receivers.reaches(m, units) {
                        m.relocate_order = Some((destination, crew::normalize_angle(facing_rad)));
                        m.relocate_with_group = false;
                        m.orient_order = None;
                        m.locked_facing = true;
                        m.beaten_zone_order = None;
                    }
                }
                _ if !receivers.owns(m) => {}
                OrderPayload::FireOnBeatenZone { center, radius } => {
                    m.beaten_zone_order = Some((center, radius));
                    m.orient_order = None;
                    m.locked_facing = false;
                }
                _ => group_move::apply_group_order(m, payload),
            }
        }
    }
}
