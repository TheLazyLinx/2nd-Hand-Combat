//! Dynamic crew assignment, casualty replacement, enemy capture, packed drag speed scaling,
//! and movement directives for crew-served emplaced weapons (ADR 0022 §2–§3). `mod.rs` holds the
//! crew constants, angle helpers, the per-tick crew step, and mount state advancement;
//! `candidates.rs` captor and recruit selection; `directive.rs` per-unit movement directives.
//!
//! Invariant: crewmen remain ordinary individual `Unit`s with normal wounds, morale, and melee;
//! only combat-effective soldiers may crew or capture a mount.

use super::{spec::UNTRAINED_HANDLING_MULT, MountDirective, MountRuntime, MountState};
use crate::{definitions::STEP, formations::project_clear, terrain::Terrain, types::*, unit::Unit};

mod candidates;
mod directive;
use candidates::*;
pub(in crate::mounts) use directive::*;

/// An assigned squad's soldiers within this distance walk to and crew its gun.
pub(crate) const ASSIGNED_RECRUIT_RADIUS_M: f64 = 12.0;
/// Any friendly soldier this close takes up a gun that has no crew.
pub(crate) const OPPORTUNISTIC_RECRUIT_RADIUS_M: f64 = 2.5;
pub(super) const CAPTURE_RADIUS_M: f64 = 2.5;
pub(super) const SEAT_RADIUS_M: f64 = 1.5;
/// A gun this close to its ordered destination has arrived.
pub(super) const RELOCATE_ARRIVAL_M: f64 = 1.2;
pub(super) const LOADER_ASSIST_RADIUS_M: f64 = 3.5;
pub(super) const TAKEOVER_DELAY_SECONDS: f64 = 1.5;

#[inline]
pub(super) fn normalize_angle(a: f64) -> f64 {
    let mut r = (a + std::f64::consts::PI) % std::f64::consts::TAU;
    if r < 0.0 {
        r += std::f64::consts::TAU;
    }
    r - std::f64::consts::PI
}

#[inline]
pub(super) fn angle_diff(a: f64, b: f64) -> f64 {
    normalize_angle(a - b).abs()
}

#[inline]
pub(super) fn handling_ticks(seconds: f64, trained: bool) -> u32 {
    let mult = if trained {
        1.0
    } else {
        UNTRAINED_HANDLING_MULT
    };
    ((seconds * mult) / STEP).round().max(1.0) as u32
}

/// Refreshes crew assignments, handles gunner casualty replacement and enemy capture, advances
/// mount setup/pack/pivot timers, and computes per-unit crewing index and drag speed multipliers.
pub(super) fn step_crew_and_states(
    mounts: &mut [MountRuntime],
    units: &mut [Unit],
    unit_crewing: &mut [Option<usize>],
    unit_speed_mult: &mut [f64],
    tick: u32,
) {
    unit_crewing.fill(None);
    unit_speed_mult.fill(1.0);
    let mut claimed = vec![false; units.len()];

    // Pass 1: retain still-valid gunners and loaders (not dead/WIA/broken/in-melee).
    for (m_idx, m) in mounts.iter_mut().enumerate() {
        if m.destroyed {
            continue;
        }
        let keep = |u_idx: usize, mount: &MountRuntime| -> bool {
            let u = &units[u_idx];
            if !u.is_combat_effective() || u.melee.contact {
                return false;
            }
            if let Some(f) = mount.faction {
                if u.placement.faction != f {
                    return false;
                }
            }
            let max_d = if mount.state.kind() == MountStateKind::Packed {
                f64::INFINITY
            } else if mount.assigned_group.is_some() && u.placement.group == mount.assigned_group {
                ASSIGNED_RECRUIT_RADIUS_M
            } else {
                4.0
            };
            u.nav.position.distance(mount.position) <= max_d
        };

        if let Some(g) = m.gunner {
            if keep(g, m) {
                claimed[g] = true;
                unit_crewing[g] = Some(m_idx);
            } else {
                m.gunner = None;
                m.clearing_until_tick = None;
                m.reloading_until_tick = None;
            }
        }
        if let Some(l) = m.loader {
            if !claimed[l] && keep(l, m) {
                claimed[l] = true;
                unit_crewing[l] = Some(m_idx);
            } else {
                m.loader = None;
            }
        }
    }

    // Pass 2: replace fallen gunners, handle enemy capture, and assign loaders/bearers.
    let takeover_ticks = (TAKEOVER_DELAY_SECONDS / STEP).round().max(1.0) as u32;
    for (m_idx, m) in mounts.iter_mut().enumerate() {
        if m.destroyed {
            continue;
        }
        // Check enemy capture when unguarded (no living non-broken defender within 2.5 m).
        if m.gunner.is_none() {
            let defender_near = m.faction.is_some_and(|owner| {
                units.iter().any(|u| {
                    u.placement.faction == owner
                        && u.is_combat_effective()
                        && u.nav.position.distance(m.position) <= CAPTURE_RADIUS_M
                })
            });
            if !defender_near {
                if let Some(captor) = pick_captor(m, units, &claimed) {
                    let new_faction = units[captor].placement.faction;
                    let captured_from_hostile =
                        m.faction.is_some_and(|f| is_hostile(f, new_faction));
                    m.faction = Some(new_faction);
                    m.assigned_group = units[captor].placement.group;
                    m.gunner = Some(captor);
                    m.loader = None;
                    m.relocate_order = None;
                    m.orient_order = None;
                    m.locked_facing = false;
                    m.beaten_zone_order = None;
                    m.clearing_until_tick = None;
                    m.reloading_until_tick = None;
                    m.takeover_ready_tick = tick.saturating_add(takeover_ticks);
                    claimed[captor] = true;
                    unit_crewing[captor] = Some(m_idx);
                    units[captor].needs_decision = true;
                    if captured_from_hostile && m.state.kind() == MountStateKind::Emplaced {
                        let target_facing = units[captor]
                            .perception
                            .primary()
                            .map(|t| {
                                (t.position.y - m.position.y).atan2(t.position.x - m.position.x)
                            })
                            .unwrap_or_else(|| {
                                normalize_angle(m.facing_rad + std::f64::consts::PI)
                            });
                        let trained = units[captor].has_proficiency(m.spec.proficiency());
                        let turn = angle_diff(m.facing_rad, target_facing);
                        let dur = handling_ticks(m.spec.turn_seconds(turn), trained);
                        m.state = MountState::Pivoting {
                            target_facing_rad: target_facing,
                            ready_tick: tick.saturating_add(dur),
                        };
                    }
                }
            }
        }

        // Friendly replacement for vacant gunner slot (promote loader first).
        if m.gunner.is_none() {
            if let Some(l) = m.loader.take() {
                m.gunner = Some(l);
                m.takeover_ready_tick = tick.saturating_add(takeover_ticks);
                units[l].needs_decision = true;
            } else if let Some(cand) = pick_friendly_candidate(m, units, &claimed) {
                m.gunner = Some(cand);
                if m.faction.is_none() {
                    m.faction = Some(units[cand].placement.faction);
                }
                if tick > 1 {
                    m.takeover_ready_tick = tick.saturating_add(takeover_ticks);
                }
                claimed[cand] = true;
                unit_crewing[cand] = Some(m_idx);
                units[cand].needs_decision = true;
            }
        }

        // Fill vacant loader slot.
        if m.loader.is_none() && m.faction.is_some() {
            if let Some(cand) = pick_friendly_candidate(m, units, &claimed) {
                m.loader = Some(cand);
                claimed[cand] = true;
                unit_crewing[cand] = Some(m_idx);
                units[cand].needs_decision = true;
            }
        }

        // Populate crew roster (gunner, loader, plus nearby assigned-group bearers).
        m.crew.clear();
        if let Some(g) = m.gunner {
            m.crew.push(g);
        }
        if let Some(l) = m.loader {
            m.crew.push(l);
        }
        if let Some(gid) = m.assigned_group {
            for (idx, u) in units.iter().enumerate() {
                if !claimed[idx]
                    && u.placement.group == Some(gid)
                    && u.is_combat_effective()
                    && u.nav.position.distance(m.position) <= ASSIGNED_RECRUIT_RADIUS_M
                {
                    m.crew.push(idx);
                    claimed[idx] = true;
                    unit_crewing[idx] = Some(m_idx);
                }
            }
        }

        // Advance mount physical transitions (Pivoting, Packing, SettingUp) and orders.
        advance_mount_state(m, units, tick);

        // Apply drag speed scaling while packed.
        if m.state.kind() == MountStateKind::Packed {
            if let Some(g) = m.gunner {
                let g_pos = units[g].nav.position;
                let has_helper = m.crew.iter().any(|&idx| {
                    idx != g
                        && units[idx].is_combat_effective()
                        && units[idx].nav.position.distance(g_pos) <= LOADER_ASSIST_RADIUS_M
                });
                let mult = if has_helper {
                    m.spec.drag_speed_crew
                } else {
                    m.spec.drag_speed_solo
                };
                unit_speed_mult[g] = mult;
                for &idx in &m.crew {
                    if idx != g {
                        unit_speed_mult[idx] = mult;
                    }
                }
            }
        }
    }
}

fn advance_mount_state(m: &mut MountRuntime, units: &[Unit], tick: u32) {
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
