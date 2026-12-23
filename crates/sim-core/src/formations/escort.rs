//! An officer with squads under him and no orders of his own goes with them instead of patrolling
//! alone (provisional numbers): he keeps a little behind the nearest squad that is
//! advancing, as a 1914 section commander stayed with his firing line. Without this he outpaced
//! his squads, found the enemy first, and closed to pistol range by himself.
//!
//! Invariants:
//! - Applies to the leader of a command group: one with fewer men of its own than any squad
//!   directly under it. A squad leader with a team attached still leads his own men.
//! - Only on the Patrol mission and in a formation other than Loose. An officer on Hold keeps his
//!   post. Orders, including the player's to his own officer, come first (`decisions`).
//! - The place is a formation slot like any other, so cover, charges and self-defence follow the
//!   usual slot rules. Reads only friendly state. No RNG.

use super::{slots, FormationSystem, GroupFormationState};
use crate::{terrain::Terrain, types::*, unit::Unit};

/// How far behind the squad's rearmost men the officer keeps.
const BEHIND_SQUAD_M: f64 = 5.0;
/// Deepest squad allowed for, so that one straggler does not draw the officer back.
const MAX_SQUAD_DEPTH_M: f64 = 20.0;
/// The officer is on his way to his slot when his goal lies this close to it (it moves each tick).
const SAME_GOAL_M: f64 = 5.0;

/// Marks the command groups among `groups` once at battle start.
pub(super) fn mark_command_groups(groups: &mut [GroupFormationState]) {
    for i in 0..groups.len() {
        let id = groups[i].group_id;
        let smallest_squad = groups
            .iter()
            .filter(|g| g.parent_id == Some(id) && !g.members.is_empty())
            .map(|g| g.members.len())
            .min();
        groups[i].commands_squads = smallest_squad.is_some_and(|n| groups[i].members.len() < n);
    }
}

impl FormationSystem {
    /// Gives every officer who goes with his squads his slot for this tick.
    pub(super) fn place_officers(&mut self, units: &[Unit], terrain: Terrain<'_>) {
        for i in 0..self.groups.len() {
            let hq = &self.groups[i];
            if !hq.commands_squads || hq.active_formation == Formation::Loose {
                continue;
            }
            let Some(officer) = hq.combat_effective_leader(units) else {
                continue;
            };
            if units[officer].doctrine.mission != Mission::Patrol {
                continue;
            }
            let from = units[officer].nav.position;
            // An officer with no squad left stays where he is.
            let slot = self
                .escorted_squad(hq.group_id, from, units)
                .map_or(from, |(squad, leader)| {
                    behind(squad, &units[leader], units, terrain)
                });
            self.unit_slots[officer] = Some(slot);
            // Hurry only on the way to that place, never when an order has him going elsewhere.
            let bound_for = units[officer].nav.goal;
            if bound_for.is_some_and(|g| g.distance(slot) <= SAME_GOAL_M) {
                self.unit_speed_mult[officer] *=
                    slots::follower_catchup_factor(from.distance(slot));
            }
        }
    }

    /// The squad under `hq_id` that the officer at `from` goes with, and its leader: the nearest
    /// one advancing, or the nearest of all when every squad holds.
    fn escorted_squad(
        &self,
        hq_id: u32,
        from: Point,
        units: &[Unit],
    ) -> Option<(&GroupFormationState, usize)> {
        self.groups
            .iter()
            .filter(|g| g.parent_id == Some(hq_id))
            .filter_map(|g| g.combat_effective_leader(units).map(|l| (g, l)))
            .min_by(|&(_, a), &(_, b)| {
                let key = |l: usize| {
                    let u = &units[l];
                    let holds = u.doctrine.mission == Mission::Hold;
                    (holds, u.nav.position.distance(from))
                };
                let ((a_holds, a_m), (b_holds, b_m)) = (key(a), key(b));
                a_holds.cmp(&b_holds).then(a_m.total_cmp(&b_m))
            })
    }

    /// Leader of the squad `unit_idx` goes with, if he is an officer placed behind one this tick.
    pub(super) fn escorted_leader(&self, unit_idx: usize, units: &[Unit]) -> Option<usize> {
        let hq = &self.groups[self.unit_group_idx[unit_idx]?];
        if !hq.commands_squads || hq.combat_effective_leader(units) != Some(unit_idx) {
            return None;
        }
        self.unit_slots[unit_idx]?;
        self.escorted_squad(hq.group_id, units[unit_idx].nav.position, units)
            .map(|(_, leader)| leader)
    }
}

/// The spot `BEHIND_SQUAD_M` behind `squad`'s rearmost men, on its leader's axis.
fn behind(
    squad: &GroupFormationState,
    leader: &Unit,
    units: &[Unit],
    terrain: Terrain<'_>,
) -> Point {
    let (at, (hx, hy)) = (leader.nav.position, squad.heading);
    let depth = squad
        .members
        .iter()
        .filter(|&&i| units[i].is_combat_effective())
        .map(|&i| {
            let p = units[i].nav.position;
            (at.x - p.x) * hx + (at.y - p.y) * hy
        })
        .fold(0.0, f64::max)
        .min(MAX_SQUAD_DEPTH_M)
        + BEHIND_SQUAD_M;
    let raw = Point {
        x: at.x - hx * depth,
        y: at.y - hy * depth,
    };
    let aim = super::lead::ahead(raw, leader);
    slots::project_clear_toward(terrain, aim, at)
}

#[cfg(test)]
#[path = "escort_tests.rs"]
mod tests;
