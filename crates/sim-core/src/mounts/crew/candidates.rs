//! Captor, friendly recruit and volunteer selection for a mount: nearest combat-effective soldier
//! within the relevant radius who could fire it, skipping soldiers already claimed this tick.

use super::*;

// Keep trained field officers free to command until the line crew need replacing, and squad
// leaders with their men.
fn crew_rank(m: &MountRuntime, u: &Unit) -> u8 {
    if !u.has_proficiency(m.spec.proficiency()) {
        return 2 + u8::from(leads_men(u));
    }
    u8::from(m.spec.field_gun() && u.placement.definition_id.contains("officer"))
}

fn leads_men(u: &Unit) -> bool {
    let id = &u.placement.definition_id;
    id.contains("officer") || id.contains("nco")
}

/// Whether `u` could fire the gun: it has rounds or he carries some, and he can clear any jam.
pub(super) fn can_be_worked_by(m: &MountRuntime, u: &Unit) -> bool {
    let rounds = m.loaded_rounds + m.reserve_rounds > 0
        || (!m.spec.field_gun() && u.inventory.count_item(m.spec.ammo_item) > 0);
    rounds && (!m.jammed || u.has_proficiency(m.spec.proficiency()))
}

/// Whether the crew it has cannot fire the gun: none of them carries rounds for an empty one, or
/// its gunner cannot clear its jam.
pub(super) fn out_of_action(m: &MountRuntime, units: &[Unit]) -> bool {
    !m.gunner
        .into_iter()
        .chain(m.loader)
        .any(|i| can_be_worked_by(m, &units[i]))
}

/// Whether a man sent to a gun some way off is still going to it.
pub(super) fn on_his_way(u: &Unit, m: &MountRuntime) -> bool {
    u.nav
        .goal
        .is_some_and(|g| g.distance(m.position) <= CAPTURE_RADIUS_M)
}

pub(super) fn pick_captor(m: &MountRuntime, units: &[Unit], claimed: &[bool]) -> Option<usize> {
    let mut best: Option<((u8, i64, u32), usize)> = None;
    for (idx, u) in units.iter().enumerate() {
        if claimed[idx] || !u.is_combat_effective() || u.melee.contact || !can_be_worked_by(m, u) {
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
    let captor = best.map(|(_, idx)| idx)?;
    Some(sent_by_leader(m, captor, units, claimed).unwrap_or(captor))
}

/// The nearest man a squad leader who reached a gun first sends to it instead of himself.
fn sent_by_leader(
    m: &MountRuntime,
    leader: usize,
    units: &[Unit],
    claimed: &[bool],
) -> Option<usize> {
    let group = units[leader].placement.group?;
    if crew_rank(m, &units[leader]) != 3 {
        return None;
    }
    let near = |u: &Unit| u.nav.position.distance(m.position);
    (0..units.len())
        .filter(|&i| {
            let u = &units[i];
            u.placement.group == Some(group)
                && !claimed[i]
                && !leads_men(u)
                && u.is_combat_effective()
                && !u.melee.contact
                && can_be_worked_by(m, u)
                && near(u) <= ASSIGNED_RECRUIT_RADIUS_M
        })
        .min_by(|&a, &b| near(&units[a]).total_cmp(&near(&units[b])))
}

pub(super) fn pick_friendly_candidate(
    m: &MountRuntime,
    units: &[Unit],
    claimed: &[bool],
) -> Option<usize> {
    let mut best: Option<((u8, u8, i64, u32), usize)> = None;
    for (idx, u) in units.iter().enumerate() {
        if claimed[idx] || !u.is_combat_effective() || u.melee.contact || !can_be_worked_by(m, u) {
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

/// The idle soldier of the gun's side, within `VOLUNTEER_RADIUS_M`, who goes to man a working gun
/// its crew has left; looked for once a second. The squad ordered away from it is left out.
pub(super) fn pick_volunteer(
    m: &MountRuntime,
    units: &[Unit],
    claimed: &[bool],
    tick: u32,
) -> Option<usize> {
    let second = (1.0 / STEP) as u32;
    if !m.ever_crewed || !tick.wrapping_add(m.id).is_multiple_of(second) {
        return None;
    }
    let owner = m.faction?;
    let near = |u: &Unit| u.nav.position.distance(m.position);
    let rank = |i: usize| (crew_rank(m, &units[i]), near(&units[i]));
    (0..units.len())
        .filter(|&i| {
            let u = &units[i];
            !claimed[i]
                && u.placement.faction == owner
                && near(u) <= VOLUNTEER_RADIUS_M
                && !(m.left_by_order && u.placement.group == m.assigned_group)
                && !(leads_men(u) && !u.has_proficiency(m.spec.proficiency()))
                && has_nothing_to_do(u)
                && can_be_worked_by(m, u)
        })
        .min_by(|&a, &b| {
            let ((ra, da), (rb, db)) = (rank(a), rank(b));
            ra.cmp(&rb).then(da.total_cmp(&db))
        })
}

/// Unhurt, holding his ground, and with no enemy to fight, no way to go and no fire on him.
fn has_nothing_to_do(u: &Unit) -> bool {
    u.is_combat_effective()
        && !u.is_lightly_wounded()
        && !u.melee.contact
        && u.combat.dressing.is_none()
        && u.nav.goal.is_none()
        && matches!(u.combat.behavior, Behavior::Defending | Behavior::Searching)
        && u.doctrine.mission == Mission::Hold
        && u.morale
            .as_ref()
            .is_none_or(|m| !m.pinned && m.suppression <= 0.0)
}
