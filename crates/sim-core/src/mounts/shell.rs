//! When a field gun may fire high explosive at a man, and when its gunner lets go of a gun he
//! cannot use (ADR 0034).
//!
//! Invariants: reads only what the gunner knows (friends he can hear or see, his own threat
//! memory) and the ground; draws no randomness.

use super::{crew::LOADER_ASSIST_RADIUS_M, targeting::sigma_rad, MountRuntime, MountSystem};
use crate::{
    aim::{is_known_friendly, FRIENDLY_ZONE_MARGIN_M},
    artillery::HE_BLAST_RADIUS_M,
    definitions::STEP,
    map,
    types::{MountStateKind, Point},
    unit::Unit,
    world::WorldView,
};

/// Room left between the edge of the blast and the nearest friend (provisional).
const BLAST_MARGIN_M: f64 = 2.0;
/// Nearest target of a field gun: the blast, its margin, and the crew's places around the gun
/// (provisional).
pub(super) const MIN_SHELL_RANGE_M: f64 = HE_BLAST_RADIUS_M + BLAST_MARGIN_M + 3.0;
/// How far ahead of the muzzle the crew makes sure its shell clears the ground.
const CREST_CHECK_M: f64 = 30.0;
/// Room a shell needs over that ground, in multiples of its scatter there: about
/// one shell in fifty at the barest crest still strikes it (provisional).
const CREST_CLEARANCE_SIGMAS: f64 = 2.0;
/// How long a gunner acts on an enemy he knew to be too close for his gun.
const CLOSE_THREAT_SECONDS: f64 = 3.0;

/// Whether the gun may fire at a man at `at`, laid `aim_height` metres above the ground there.
/// Always true of a machine gun.
pub(super) fn may_fire_at(
    mount: &MountRuntime,
    g_idx: usize,
    world: WorldView<'_>,
    at: Point,
    aim_height: f64,
) -> bool {
    !mount.spec.field_gun()
        || (mount.position.distance(at) >= MIN_SHELL_RANGE_M
            && !friends_in_blast(g_idx, world, at)
            && clears_crest(mount, g_idx, world, at, aim_height))
}

/// Whether shells on an ordered zone whose near edge is `near_edge` metres off could reach the
/// crew. Never true of a machine gun.
pub(super) fn zone_too_near(mount: &MountRuntime, near_edge: f64) -> bool {
    mount.spec.field_gun() && near_edge < MIN_SHELL_RANGE_M
}

/// How much further than a machine gun's margin a field gun keeps an ordered zone from friends.
pub(super) fn blast_beyond_zone_margin(mount: &MountRuntime) -> f64 {
    if mount.spec.field_gun() {
        HE_BLAST_RADIUS_M + BLAST_MARGIN_M - FRIENDLY_ZONE_MARGIN_M
    } else {
        0.0
    }
}

fn friends_in_blast(g_idx: usize, world: WorldView<'_>, at: Point) -> bool {
    let gunner = &world.units[g_idx];
    let faction = gunner.placement.faction;
    let radius = HE_BLAST_RADIUS_M + BLAST_MARGIN_M;
    world
        .spatial
        .any_ally_in_radius(at, radius, faction, |entry| {
            entry.position.distance(at) <= radius
                && !crate::types::is_hostile(faction, entry.faction)
                && is_known_friendly(world.terrain, gunner, &world.units[entry.index()])
        })
}

/// Whether the line to `aim_height` metres over the ground at `at` leaves a field gun's shell room
/// over the ground just ahead of the gun. Always true of a machine gun.
pub(super) fn clears_crest(
    mount: &MountRuntime,
    g_idx: usize,
    world: WorldView<'_>,
    at: Point,
    aim_height: f64,
) -> bool {
    if !mount.spec.field_gun() {
        return true;
    }
    let ground = |p: Point| world.terrain.cache.ground_height(world.terrain.map, p);
    let from = mount.position;
    let dist = from.distance(at);
    let z0 = ground(from) + mount.spec.muzzle_height;
    let z1 = ground(at) + aim_height;
    let gunner = &world.units[g_idx];
    let trained = gunner.has_proficiency(mount.spec.proficiency());
    let room = CREST_CLEARANCE_SIGMAS * sigma_rad(mount, gunner, trained, world.tick);
    let steps = CREST_CHECK_M.min(dist - 1.0).max(0.0) as u32;
    (1..=steps).all(|s| {
        let share = f64::from(s) / dist;
        z0 + (z1 - z0) * share - ground(map::point(from, at, share)) >= f64::from(s) * room
    })
}

/// True when a seated gunner is better served by his own weapon than by his gun: it has no
/// ammunition, it has a jam he is not trained to clear, or it is a field gun and the enemy is
/// too close for its shells.
pub(super) fn fights_for_himself(mount: &MountRuntime, units: &[Unit], tick: u32) -> bool {
    let Some(g) = mount.gunner else {
        return false;
    };
    let gunner = &units[g];
    if out_of_rounds(mount, units)
        || (mount.jammed && !gunner.has_proficiency(mount.spec.proficiency()))
    {
        return true;
    }
    mount.spec.field_gun()
        && mount.state.kind() == MountStateKind::Emplaced
        && gunner.perception.threats_slice().iter().any(|t| {
            f64::from(tick.saturating_sub(t.tick)) * STEP <= CLOSE_THREAT_SECONDS
                && t.position.distance(mount.position) < MIN_SHELL_RANGE_M
        })
}

/// True when the gun has nothing left to fire and no crewman beside it carries any.
pub(super) fn out_of_rounds(mount: &MountRuntime, units: &[Unit]) -> bool {
    mount.loaded_rounds == 0
        && mount.reserve_rounds == 0
        && (mount.spec.field_gun()
            || !mount.crew.iter().any(|&c| {
                units[c].is_combat_effective()
                    && units[c].nav.position.distance(mount.position) <= LOADER_ASSIST_RADIUS_M
                    && units[c].inventory.count_item(mount.spec.ammo_item) > 0
            }))
}

impl MountSystem {
    /// True when `unit_idx` serves a gun that will not fire again: he is with one that has nothing
    /// left to fire, or is a trained man of the team whose gun was destroyed.
    pub(crate) fn serves_lost_gun(&self, unit_idx: usize, units: &[Unit]) -> bool {
        let man = &units[unit_idx];
        let group = man.placement.group;
        let crewing = self.unit_crewing.get(unit_idx).copied().flatten();
        crewing.is_some_and(|m| out_of_rounds(&self.mounts[m], units))
            || (crewing.is_none()
                && group.is_some()
                && self.mounts.iter().any(|m| {
                    m.destroyed
                        && m.original_assigned_group == group
                        && man.has_proficiency(m.spec.proficiency())
                }))
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
