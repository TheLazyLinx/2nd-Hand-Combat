//! Who can fight the second of two linked battles, and how they are set up for it (#238).
//!
//! `EngagementRecord::muster` takes the second battle as its author wrote it, for the full original
//! force, and leaves in it only the men still fit and the squads they belong to. What it returns
//! can be shown and edited; `Battle::resume` starts it.
//!
//! Invariants:
//! - The men, their squads and their doctrine come from the record. The authored battle gives them
//!   only a place each, a plan for each squad, and a mission, charge distance and formation.
//! - Men of that side who did not fight the first battle are reinforcements. They come in squads of
//!   their own, as authored, and never fill the gaps in a squad that fought.
//! - The one gap that is filled is a prisoner's (`replace_prisoners`): he is sent away, and a new man
//!   of his kind takes his place in his squad.
//! - Nothing here carries wounds, rounds or morale: they are not in a scenario, and `resume` takes
//!   them from the record.

use super::record::{EngagementRecord, Fate, SoldierRecord};
use crate::{orders::cut_waits_on_the_missing, types::*};
use std::collections::BTreeSet;

/// The IDs up to `last` that are not `taken`: first those after `after`, in order, then from 1.
pub(super) fn fresh_ids(
    after: u32,
    last: u32,
    taken: &BTreeSet<u32>,
) -> impl Iterator<Item = u32> + '_ {
    let above = (after < last)
        .then(|| after + 1..=last)
        .into_iter()
        .flatten();
    let below = 1..after.min(last.saturating_add(1));
    above.chain(below).filter(|id| !taken.contains(id))
}

/// Each of `prisoners` with the next of `free` to take his place; refused if `free` runs out.
pub(super) fn assign(
    prisoners: impl Iterator<Item = u32>,
    mut free: impl Iterator<Item = u32>,
) -> Result<Vec<(u32, u32)>, String> {
    prisoners
        .map(|id| {
            let new = free.next().ok_or_else(|| {
                format!("No soldier ID is left for the man who takes prisoner #{id}'s place.")
            })?;
            Ok((id, new))
        })
        .collect()
}

impl EngagementRecord {
    /// The men of `faction` still able to fight, in ID order.
    pub(super) fn fit_men(&self, faction: u32) -> impl Iterator<Item = &SoldierRecord> {
        (self.soldiers.iter())
            .filter(move |s| s.placement.faction == faction && s.fate == Fate::Fit)
    }

    /// Finds a new man for every prisoner of `faction`, one for one, with an ID nobody has in this
    /// battle or in `next`. It follows on the side's own IDs, so it tells nothing of the enemy's;
    /// past the largest ID it goes on from the smallest free one (#338). Refused, with nothing
    /// changed, if there are not IDs enough.
    pub(crate) fn replace_prisoners(
        &mut self,
        faction: u32,
        next: &Scenario,
    ) -> Result<(), String> {
        let fought = || self.soldiers.iter().map(|m| &m.placement);
        let all = || fought().chain(&next.units);
        let own = all().filter(|u| u.faction == faction).map(|u| u.id);
        let taken: BTreeSet<u32> = all().map(|u| u.id).collect();
        let free = fresh_ids(own.max().unwrap_or(0), u32::MAX, &taken);
        let prisoners = (self.soldiers.iter())
            .filter(|m| m.placement.faction == faction && m.fate == Fate::Surrendered);
        let replacements = assign(prisoners.map(|m| m.placement.id), free)?;
        self.replacements = replacements;
        Ok(())
    }

    /// The new men who take a prisoner's place in the next battle.
    pub(crate) fn newcomers(&self) -> impl Iterator<Item = u32> + '_ {
        self.replacements.iter().map(|&(_, id)| id)
    }

    /// The squad of the prisoner whose place `id` takes; `None` if he takes nobody's.
    fn replaces_in(&self, id: u32) -> Option<Option<u32>> {
        let &(prisoner, _) = self.replacements.iter().find(|&&(_, new)| new == id)?;
        Some(self.man(prisoner)?.placement.group)
    }

    /// Whether `unit`, on the side carried into the second battle, is new to it. Refused if he is a
    /// man the first battle lost, or would join a squad that fought it in nobody's place.
    pub(super) fn is_fresh(&self, unit: &UnitPlacement) -> Result<bool, String> {
        let id = unit.id;
        if self.fit_men(unit.faction).any(|m| m.placement.id == id) {
            return Ok(false);
        }
        if self.soldiers.iter().any(|m| m.placement.id == id) {
            return Err(format!(
                "Soldier #{id} is not among the men fit to fight on."
            ));
        }
        if self
            .replaces_in(id)
            .is_some_and(|squad| squad == unit.group)
        {
            return Ok(true);
        }
        let fought = |id: u32| self.groups.iter().any(|g| g.id == id);
        if unit.group.is_none_or(fought) {
            return Err(format!(
                "Soldier #{id} is a reinforcement and must be in a new squad."
            ));
        }
        Ok(true)
    }

    /// The second battle `next`, with `faction` reduced to the men this one left it and any
    /// reinforcements `next` has. `next` places every man who might have come through. The other
    /// side is `next`'s own.
    ///
    /// The men keep the doctrine they had, but for the mission, charge distance and formation: those
    /// are what `next` sets for the side, or else to hold, not to charge, and to stand where each is
    /// put. In the formation they attacked in they would leave their places at once to form it.
    pub fn muster(&self, faction: u32, mut next: Scenario) -> Result<Scenario, String> {
        let task = |d: &DoctrineOverrides| {
            (
                d.mission.unwrap_or(Mission::Hold),
                d.charge_distance.unwrap_or(0.0),
                d.formation.unwrap_or(Formation::Loose),
            )
        };
        let own = (self.factions.iter().find(|f| f.id == faction))
            .ok_or("That side did not fight the first battle.")?;
        let side = (next.factions.iter_mut().find(|f| f.id == faction))
            .ok_or("The second battle does not have that side.")?;
        let (mission, charge_distance, formation) = task(&side.doctrine);
        side.doctrine = own.doctrine.clone();
        side.doctrine.mission = Some(mission);
        side.doctrine.charge_distance = Some(charge_distance);
        side.doctrine.formation = Some(formation);

        let mut units = Vec::new();
        for man in self.fit_men(faction) {
            let id = man.placement.id;
            let place = (next.units.iter().find(|u| u.id == id))
                .ok_or_else(|| format!("The second battle has no place for soldier #{id}."))?;
            let mut placement = man.placement_at(place.position);
            clear_task(&mut placement.doctrine);
            units.push(placement);
        }
        if units.is_empty() {
            return Err("Nobody on that side is fit to fight on.".into());
        }
        for &(prisoner, id) in &self.replacements {
            let place = next.units.iter().find(|u| u.id == prisoner);
            let (Some(man), Some(place)) = (self.man(prisoner), place) else {
                return Err(format!(
                    "The second battle has no place for soldier #{prisoner}."
                ));
            };
            let mut newcomer = UnitPlacement {
                id,
                loadout: place.loadout.clone(),
                ..man.placement_at(place.position)
            };
            clear_task(&mut newcomer.doctrine);
            units.push(newcomer);
        }

        let fought = |id: u32| self.soldiers.iter().any(|m| m.placement.id == id);
        let own_side = next.units.iter().filter(|u| u.faction == faction);
        for unit in own_side.filter(|u| !fought(u.id)) {
            self.is_fresh(unit)?;
            units.push(unit.clone());
        }

        let own_groups = |groups: &[GroupDefinition]| {
            let own = groups.iter().filter(|g| g.faction == faction);
            own.cloned().collect::<Vec<_>>()
        };
        let mut groups = own_groups(&self.groups);
        for group in &mut groups {
            clear_task(&mut group.doctrine);
            let authored = next.groups.iter().find(|g| g.id == group.id);
            group.standing_plan = authored.and_then(|g| g.standing_plan.clone());
        }
        let mut fresh = own_groups(&next.groups);
        fresh.retain(|g| self.groups.iter().all(|old| old.id != g.id));
        groups.extend(fresh);
        drop_the_empty(&mut groups, &units);
        cut_waits_on_the_missing(&mut groups, faction);
        for gun in &mut next.emplaced_weapons {
            let ours = |id: u32| {
                next.groups
                    .iter()
                    .any(|g| g.id == id && g.faction == faction)
            };
            if (gun.assigned_group).is_some_and(|id| ours(id) && groups.iter().all(|g| g.id != id))
            {
                gun.assigned_group = None;
            }
        }
        next.groups.retain(|g| g.faction != faction);
        next.groups.extend(groups);
        next.groups.sort_by_key(|g| g.id);
        next.units.retain(|u| u.faction != faction);
        next.units.extend(units);
        next.units.sort_by_key(|u| u.id);
        self.appoint_commander(faction, &mut next)?;
        Ok(next)
    }

    /// In Officer Mode on `faction`'s side, whoever commanded at the end of the first battle
    /// commands the second.
    pub(super) fn appoint_commander(
        &self,
        faction: u32,
        next: &mut Scenario,
    ) -> Result<(), String> {
        let config = next.officer_mode.as_mut();
        if let Some(config) = config.filter(|c| c.player_faction == faction) {
            let (id, _) = self
                .commander
                .ok_or("Nobody commanded this side at the end of the first battle.")?;
            config.commander_unit_id = Some(id);
        }
        Ok(())
    }
}

/// Leaves the groups that have one of `units` in them or below them. A group whose listed leader is
/// gone has none listed, so its men choose one as they do in battle.
fn drop_the_empty(groups: &mut Vec<GroupDefinition>, units: &[UnitPlacement]) {
    loop {
        let parents: Vec<u32> = groups.iter().filter_map(|g| g.parent).collect();
        let before = groups.len();
        groups.retain(|g| parents.contains(&g.id) || units.iter().any(|u| u.group == Some(g.id)));
        if groups.len() == before {
            break;
        }
    }
    for g in groups {
        let member = |id| units.iter().any(|u| u.id == id && u.group == Some(g.id));
        g.leader = g.leader.filter(|&id| member(id));
    }
}

/// Drops the mission, charge distance and formation set below the side, so that the side's apply.
fn clear_task(doctrine: &mut DoctrineOverrides) {
    (doctrine.mission, doctrine.charge_distance) = (None, None);
    doctrine.formation = None;
}

impl SoldierRecord {
    /// He as he was first placed, now at `position`. His equipment and condition are left out: the
    /// record has them as they are now.
    pub(super) fn placement_at(&self, position: Point) -> UnitPlacement {
        UnitPlacement {
            position,
            loadout: None,
            starting_condition: None,
            ..self.placement.clone()
        }
    }
}

#[cfg(test)]
#[path = "muster_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "replacement_tests.rs"]
mod replacement_tests;
