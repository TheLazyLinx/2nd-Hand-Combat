//! Captor and friendly recruit selection for a mount: nearest combat-effective soldier within
//! the relevant radius, skipping soldiers already claimed this tick.

use super::*;

// Keep trained field officers free to command until the line crew need replacing.
fn crew_rank(m: &MountRuntime, u: &Unit) -> u8 {
    if !u.has_proficiency(m.spec.proficiency()) {
        return 2;
    }
    u8::from(m.spec.field_gun() && u.placement.definition_id.contains("officer"))
}

pub(super) fn pick_captor(m: &MountRuntime, units: &[Unit], claimed: &[bool]) -> Option<usize> {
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
        let prof_rank = crew_rank(m, u);
        let key = (prof_rank, (d * 1000.0).round() as i64, u.placement.id);
        if best.is_none_or(|(bk, _)| key < bk) {
            best = Some((key, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

pub(super) fn pick_friendly_candidate(
    m: &MountRuntime,
    units: &[Unit],
    claimed: &[bool],
) -> Option<usize> {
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
        let prof_rank = crew_rank(m, u);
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
