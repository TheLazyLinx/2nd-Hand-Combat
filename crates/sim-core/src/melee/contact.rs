//! Who is in reach of whom (ADR 0015 §3, §5, §7): post-movement contact detection, pairing and
//! initiative, disengagement free strikes, and Broken men caught by an enemy.
//!
//! Invariant: contact is physical reach on post-movement positions, checked against terrain; it
//! needs no perception and draws no RNG.

use super::{potential_reach, reach, MeleeState};
use crate::{
    definitions::{MELEE, STEP},
    spatial::SpatialGrid,
    types::*,
    unit::Unit,
};

struct ContactScan {
    opponent: Option<(f64, u32)>,
    reached_by: Option<(f64, u32)>,
    contact: bool,
    reach_ids: Vec<u32>,
    free_strike: Option<(u32, usize)>,
}

/// Physical reach test for melee across solid terrain and obstacles.
/// Uses `any_target_ray_clear_t` from attacker strike height to defender target heights: full
/// walls, ground crests, and low cover shielding a prone body block reach, while standing
/// soldiers may still reach over short (0.9 m) walls. Future geometry expansion should require
/// unobstructed strike motion and > 50% exposed body surface area.
#[inline]
fn melee_clear(terrain: crate::terrain::Terrain<'_>, attacker: &Unit, defender: &Unit) -> bool {
    crate::map::any_target_ray_clear_t(
        terrain,
        attacker.nav.position,
        defender.nav.position,
        attacker.body().muzzle_height(),
        defender.body().target_heights(),
    )
}

/// Returns indices of Broken units that currently have a living hostile within physical melee
/// reach on post-movement positions (used to enforce immediate surrender before combat actions,
/// ADR 0015 §7).
pub(crate) fn broken_in_contact(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: crate::terrain::Terrain<'_>,
    radius: f64,
    tick: u32,
) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if !u.can_act() || !u.is_broken() {
            continue;
        }
        let my_reach = potential_reach(u, tick).unwrap_or(0.0);
        let pos = u.nav.position;
        let faction = u.placement.faction;
        let mut contacted = false;
        spatial.query_hostile_radius(pos, radius, faction, |entry| {
            if contacted || !is_hostile(faction, entry.faction) {
                return;
            }
            let other = &units[entry.index()];
            if !other.can_act() {
                return;
            }
            let edge = entry.position.distance(pos) - u.def.body_radius - other.def.body_radius;
            let their_reach = potential_reach(other, tick).unwrap_or(0.0);
            let i_reach = my_reach > 0.0 && edge <= my_reach && melee_clear(terrain, u, other);
            let other_reach =
                their_reach > 0.0 && edge <= their_reach && melee_clear(terrain, other, u);
            if i_reach || other_reach {
                contacted = true;
            }
        });
        if contacted {
            out.push(i);
        }
    }
    out
}

/// Post-movement contact detection, pairing, initiative, disengagement free strikes, and charge
/// arrival (ADR 0015 §3, §5, §8). Mutates only `MeleeState` and charge-arrival behaviour.
pub(crate) fn update_contacts(
    units: &mut [Unit],
    spatial: &SpatialGrid,
    terrain: crate::terrain::Terrain<'_>,
    radius: f64,
    tick: u32,
    moved: &[bool],
) {
    let scans: Vec<Option<ContactScan>> = (0..units.len())
        .map(|i| scan(units, spatial, terrain, radius, tick, moved, i))
        .collect();
    let mut new_pairs = Vec::new();
    for (i, scan) in scans.into_iter().enumerate() {
        let u = &mut units[i];
        let Some(scan) = scan else {
            if u.melee.contact || u.melee.opponent.is_some() || !u.melee.reach_contacts.is_empty() {
                u.melee = MeleeState::default();
            }
            continue;
        };
        let opponent = scan.opponent.map(|(_, id)| id);
        if opponent.is_some() && opponent != u.melee.opponent {
            new_pairs.push(i);
        }
        let was_contact = u.melee.contact;
        u.melee.opponent = opponent;
        u.melee.outreached_by = scan
            .reached_by
            .filter(|_| opponent.is_none())
            .map(|(_, id)| id);
        u.melee.contact = scan.contact;
        u.melee.reach_contacts = scan.reach_ids;
        u.melee.free_strike = scan.free_strike.map(|(_, idx)| idx);
        if scan.contact && u.combat.behavior == Behavior::Charging {
            u.melee.charge_bonus = true;
        }
        if scan.contact || u.combat.behavior == Behavior::Charging {
            u.melee.engaged_tick = tick;
        }
        if scan.contact
            && !u.is_broken()
            && !matches!(u.combat.behavior, Behavior::Melee | Behavior::FallingBack)
        {
            u.combat.behavior = Behavior::Melee;
            u.nav.goal = None;
            u.nav.route.clear();
            u.needs_decision = true;
        } else if was_contact && !scan.contact {
            u.needs_decision = true;
        }
    }
    let delay = (MELEE.initiative_delay_seconds / STEP).round() as u32;
    for &i in &new_pairs {
        let Some(opp_id) = units[i].melee.opponent else {
            continue;
        };
        let Ok(j) = units.binary_search_by_key(&opp_id, |u| u.placement.id) else {
            continue;
        };
        if !new_pairs.contains(&j) || units[j].melee.opponent != Some(units[i].placement.id) {
            continue;
        }
        let reach_i = reach(&units[i], tick).unwrap_or(0.0);
        let reach_j = reach(&units[j], tick).unwrap_or(0.0);
        let shorter = reach_i < reach_j - 1e-9
            || ((reach_i - reach_j).abs() <= 1e-9 && units[i].placement.id > units[j].placement.id);
        if shorter {
            units[i].melee.strike_cooldown = units[i].melee.strike_cooldown.max(delay);
        }
    }
}

fn scan(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: crate::terrain::Terrain<'_>,
    radius: f64,
    tick: u32,
    moved: &[bool],
    i: usize,
) -> Option<ContactScan> {
    let u = &units[i];
    if !u.can_act() {
        return None;
    }
    let my_reach = potential_reach(u, tick)?;
    let ready_reach = reach(u, tick);
    let pos = u.nav.position;
    let faction = u.placement.faction;
    let mut out = ContactScan {
        opponent: None,
        reached_by: None,
        contact: false,
        reach_ids: Vec::new(),
        free_strike: None,
    };
    spatial.query_hostile_radius(pos, radius, faction, |entry| {
        if !is_hostile(faction, entry.faction) {
            return;
        }
        let other = &units[entry.index()];
        if !other.can_act() {
            return;
        }
        let edge = entry.position.distance(pos) - u.def.body_radius - other.def.body_radius;
        let their_reach = potential_reach(other, tick).unwrap_or(0.0);
        if edge > my_reach.max(their_reach) {
            return;
        }
        let i_clear = edge <= my_reach && melee_clear(terrain, u, other);
        let other_clear =
            their_reach > 0.0 && edge <= their_reach && melee_clear(terrain, other, u);
        if i_clear || other_clear {
            out.contact = true;
        }
        if ready_reach.is_some_and(|r| edge <= r) && i_clear {
            out.reach_ids.push(entry.id);
        }
        let nearer = |held: Option<(f64, u32)>| {
            held.is_none_or(|(best, id)| {
                edge < best - 1e-12 || ((edge - best).abs() <= 1e-12 && entry.id < id)
            })
        };
        if i_clear && nearer(out.opponent) {
            out.opponent = Some((edge, entry.id));
        }
        if other_clear && nearer(out.reached_by) {
            out.reached_by = Some((edge, entry.id));
        }
    });
    out.reach_ids.sort_unstable();
    if ready_reach.is_some() {
        for &id in &u.melee.reach_contacts {
            if out.reach_ids.binary_search(&id).is_ok() {
                continue;
            }
            let Ok(j) = units.binary_search_by_key(&id, |x| x.placement.id) else {
                continue;
            };
            if moved.get(j).copied().unwrap_or(false)
                && units[j].can_act()
                && out.free_strike.is_none_or(|(best, _)| id < best)
            {
                out.free_strike = Some((id, j));
            }
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "contact_tests.rs"]
mod tests;
