//! Dynamic crew assignment, casualty replacement, enemy capture, packed drag speed scaling,
//! and movement directives for crew-served emplaced weapons (ADR 0022 §2–§3).
//!
//! Invariant: crewmen remain ordinary individual `Unit`s with normal wounds, morale, and melee;
//! only combat-effective soldiers may crew or capture a mount.

use super::{spec::UNTRAINED_HANDLING_MULT, MountDirective, MountRuntime, MountState};
use crate::{definitions::STEP, formations::project_clear, terrain::Terrain, types::*, unit::Unit};

pub(super) const ASSIGNED_RECRUIT_RADIUS_M: f64 = 12.0;
pub(super) const OPPORTUNISTIC_RECRUIT_RADIUS_M: f64 = 2.5;
pub(super) const CAPTURE_RADIUS_M: f64 = 2.5;
pub(super) const SEAT_RADIUS_M: f64 = 1.5;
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
                        let trained = units[captor].has_proficiency(WeaponProficiency::HeavyMg);
                        let dur = handling_ticks(m.spec.pivot_seconds, trained);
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

fn pick_captor(m: &MountRuntime, units: &[Unit], claimed: &[bool]) -> Option<usize> {
    let mut best: Option<((u8, i64, u32), usize)> = None;
    for (idx, u) in units.iter().enumerate() {
        if claimed[idx] || !u.is_combat_effective() || u.melee.contact {
            continue;
        }
        if let Some(owner) = m.faction {
            if !is_hostile(owner, u.placement.faction) {
                continue;
            }
        }
        let d = u.nav.position.distance(m.position);
        if d > CAPTURE_RADIUS_M {
            continue;
        }
        let prof_rank = if u.has_proficiency(WeaponProficiency::HeavyMg) {
            0
        } else {
            1
        };
        let key = (prof_rank, (d * 1000.0).round() as i64, u.placement.id);
        if best.is_none_or(|(bk, _)| key < bk) {
            best = Some((key, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

fn pick_friendly_candidate(m: &MountRuntime, units: &[Unit], claimed: &[bool]) -> Option<usize> {
    let mut best: Option<((u8, u8, i64, u32), usize)> = None;
    for (idx, u) in units.iter().enumerate() {
        if claimed[idx] || !u.is_combat_effective() || u.melee.contact {
            continue;
        }
        if let Some(owner) = m.faction {
            if u.placement.faction != owner {
                continue;
            }
        }
        let same_group = m.assigned_group.is_some() && u.placement.group == m.assigned_group;
        let max_d = if same_group {
            ASSIGNED_RECRUIT_RADIUS_M
        } else {
            OPPORTUNISTIC_RECRUIT_RADIUS_M
        };
        let d = u.nav.position.distance(m.position);
        if d > max_d {
            continue;
        }
        let prof_rank = if u.has_proficiency(WeaponProficiency::HeavyMg) {
            0
        } else {
            1
        };
        let grp_rank = if same_group { 0 } else { 1 };
        let key = (
            prof_rank,
            grp_rank,
            (d * 1000.0).round() as i64,
            u.placement.id,
        );
        if best.is_none_or(|(bk, _)| key < bk) {
            best = Some((key, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

fn advance_mount_state(m: &mut MountRuntime, units: &[Unit], tick: u32) {
    let Some(g) = m.gunner else {
        return;
    };
    let gunner = &units[g];
    let seated = gunner.nav.position.distance(m.position) <= SEAT_RADIUS_M;
    let trained = gunner.has_proficiency(WeaponProficiency::HeavyMg);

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
            if seated && tick >= ready_tick {
                m.facing_rad = normalize_angle(target_facing_rad);
                m.state = MountState::Emplaced;
                m.relocate_order = None;
            }
        }
        MountState::Packed => {
            if let Some((dest, target_facing)) = m.relocate_order {
                if gunner.nav.position.distance(dest) <= 1.2 {
                    let dur = handling_ticks(m.spec.setup_seconds, trained);
                    m.state = MountState::SettingUp {
                        target_facing_rad: normalize_angle(target_facing),
                        ready_tick: tick.saturating_add(dur),
                    };
                }
            }
        }
        MountState::Emplaced => {
            if let Some((dest, _)) = m.relocate_order {
                if seated && m.position.distance(dest) > 1.2 {
                    let dur = handling_ticks(m.spec.pack_seconds, trained);
                    m.state = MountState::Packing {
                        ready_tick: tick.saturating_add(dur),
                    };
                    m.reloading_until_tick = None;
                    return;
                }
            }
            if let Some(target_facing) = m.orient_order.take() {
                if seated && angle_diff(m.facing_rad, target_facing) > 0.05 {
                    let dur = handling_ticks(m.spec.pivot_seconds, trained);
                    m.state = MountState::Pivoting {
                        target_facing_rad: normalize_angle(target_facing),
                        ready_tick: tick.saturating_add(dur),
                    };
                }
            }
        }
    }
}

/// Computes the movement/hold directive for a unit currently assigned to a mount, if any.
pub(super) fn unit_directive(
    mount: &MountRuntime,
    unit_idx: usize,
    units: &[Unit],
    terrain: Terrain<'_>,
) -> Option<MountDirective> {
    let u = &units[unit_idx];
    if !u.is_combat_effective() || u.melee.contact {
        return None;
    }
    let is_gunner = mount.gunner == Some(unit_idx);
    let is_loader = mount.loader == Some(unit_idx);

    if is_gunner {
        if mount.state.kind() == MountStateKind::Packed {
            if let Some((dest, _)) = mount.relocate_order {
                if u.nav.position.distance(dest) > 1.0 {
                    return Some(MountDirective {
                        move_to: Some(project_clear(terrain, dest)),
                        hold: false,
                    });
                }
            }
            return None;
        }
        if u.nav.position.distance(mount.position) > 0.9 {
            return Some(MountDirective {
                move_to: Some(project_clear(terrain, mount.position)),
                hold: false,
            });
        }
        return Some(MountDirective {
            move_to: None,
            hold: true,
        });
    }

    if is_loader || mount.crew.contains(&unit_idx) {
        let anchor = if mount.state.kind() == MountStateKind::Packed {
            mount
                .gunner
                .map(|g| units[g].nav.position)
                .unwrap_or(mount.position)
        } else {
            mount.position
        };
        let (fx, fy) = (mount.facing_rad.cos(), mount.facing_rad.sin());
        let side = if is_loader { 1.0 } else { -1.0 };
        let offset = Point {
            x: anchor.x - fx * 0.9 - fy * 0.8 * side,
            y: anchor.y - fy * 0.9 + fx * 0.8 * side,
        };
        let spot = project_clear(terrain, offset);
        if u.nav.position.distance(spot) > 1.4 {
            return Some(MountDirective {
                move_to: Some(spot),
                hold: false,
            });
        }
        return Some(MountDirective {
            move_to: None,
            hold: true,
        });
    }

    None
}
