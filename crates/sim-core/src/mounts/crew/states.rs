//! A mount's physical transitions: packing, moving with its gunner, setting up and turning
//! (ADR 0022 §2, §7).

use super::*;

pub(super) fn advance_mount_state(m: &mut MountRuntime, units: &[Unit], tick: u32) {
    let Some(g) = m.gunner else {
        return;
    };
    let gunner = &units[g];
    let seated = gunner.nav.position.distance(m.position) <= SEAT_RADIUS_M;
    let trained = gunner.has_proficiency(m.spec.proficiency());

    match m.state {
        MountState::Pivoting {
            target_facing_rad,
            ready_tick,
        } => {
            if seated && tick >= ready_tick {
                m.facing_rad = normalize_angle(target_facing_rad);
                m.state = MountState::Emplaced;
            }
        }
        MountState::Packing { ready_tick } => {
            if seated && tick >= ready_tick {
                m.state = MountState::Packed;
            }
        }
        MountState::SettingUp {
            target_facing_rad,
            ready_tick,
        } => {
            if seated && m.must_relocate() {
                // A new order takes the gun elsewhere: the crew stops, and packs up again only
                // the part of the gun it has set up.
                let setup = handling_ticks(m.spec.setup_seconds, trained);
                let left = ready_tick.saturating_sub(tick).min(setup);
                let pack = handling_ticks(m.spec.pack_seconds, trained);
                let done = f64::from(setup - left) / f64::from(setup);
                let dur = (f64::from(pack) * done).round().max(1.0) as u32;
                m.state = MountState::Packing {
                    ready_tick: tick.saturating_add(dur),
                };
            } else if seated && tick >= ready_tick {
                m.facing_rad = normalize_angle(target_facing_rad);
                m.state = MountState::Emplaced;
            }
        }
        MountState::Packed => {
            if let Some((dest, target_facing)) = m.relocate_order {
                if gunner.nav.position.distance(dest) <= RELOCATE_ARRIVAL_M {
                    let dur = handling_ticks(m.spec.setup_seconds, trained);
                    m.state = MountState::SettingUp {
                        target_facing_rad: normalize_angle(target_facing),
                        ready_tick: tick.saturating_add(dur),
                    };
                    // Carried out: an order that arrives during set-up is a new one.
                    m.relocate_order = None;
                }
            } else if stays_here(gunner) {
                let facing = gunner.perception.primary().map_or(m.facing_rad, |t| {
                    (t.position.y - m.position.y).atan2(t.position.x - m.position.x)
                });
                m.state = MountState::SettingUp {
                    target_facing_rad: normalize_angle(facing),
                    ready_tick: tick.saturating_add(handling_ticks(m.spec.setup_seconds, trained)),
                };
            }
        }
        // Orders wait for the gunner to reach his gun.
        MountState::Emplaced if !seated => {}
        MountState::Emplaced => {
            if m.must_relocate() {
                let dur = handling_ticks(m.spec.pack_seconds, trained);
                m.state = MountState::Packing {
                    ready_tick: tick.saturating_add(dur),
                };
                m.reloading_until_tick = None;
                return;
            }
            // Already there: the order is done, bar turning to a facing it named. A squad's order
            // names none, and so short a move gives no direction of travel to face.
            if let Some((_, target_facing)) = m.relocate_order.take() {
                if !m.relocate_with_group {
                    m.orient_order.get_or_insert(target_facing);
                }
            }
            if let Some(target_facing) = m.orient_order.take() {
                let turn = angle_diff(m.facing_rad, target_facing);
                if turn > 0.05 {
                    let dur = handling_ticks(m.spec.turn_seconds(turn), trained);
                    m.state = MountState::Pivoting {
                        target_facing_rad: normalize_angle(target_facing),
                        ready_tick: tick.saturating_add(dur),
                    };
                }
            }
        }
    }
}

/// Whether the gunner of a packed gun with no orders to take it anywhere stays where he is: he
/// holds his ground, or has stopped to fight. One on patrol or falling back carries it along.
fn stays_here(gunner: &Unit) -> bool {
    gunner.nav.goal.is_none()
        && (gunner.doctrine.mission == Mission::Hold
            || gunner.combat.behavior == Behavior::Engaging)
}
