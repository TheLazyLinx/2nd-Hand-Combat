//! Who can fight the second of two linked battles, and how they are set up for it (#238).
//!
//! `EngagementRecord::muster` takes the second battle as its author wrote it, for the full original
//! force, and leaves in it only the men still fit and the squads they belong to. What it returns
//! can be shown and edited; `Battle::resume` starts it.
//!
//! Invariants:
//! - The men, their squads and their doctrine come from the record. The authored battle gives them
//!   only a place each, a plan for each squad, and a mission and charge distance.
//! - Nothing here carries wounds, rounds or morale: they are not in a scenario, and `resume` takes
//!   them from the record.

use super::record::{EngagementRecord, Fate, SoldierRecord};
use crate::{orders::cut_waits_on_the_missing, types::*};

impl EngagementRecord {
    /// The men of `faction` still able to fight, in ID order.
    pub(super) fn fit_men(&self, faction: u32) -> impl Iterator<Item = &SoldierRecord> {
        (self.soldiers.iter())
            .filter(move |s| s.placement.faction == faction && s.fate == Fate::Fit)
    }

    /// The second battle `next`, with `faction` reduced to the men this one left it. `next` places
    /// every man who might have come through. The other side is `next`'s own.
    ///
    /// The men keep the doctrine they had, but for the mission and charge distance: those are what
    /// `next` sets for the side, or to hold and not to charge if it sets none.
    pub fn muster(&self, faction: u32, mut next: Scenario) -> Result<Scenario, String> {
        let task = |d: &DoctrineOverrides| {
            (
                d.mission.unwrap_or(Mission::Hold),
                d.charge_distance.unwrap_or(0.0),
            )
        };
        let own = (self.factions.iter().find(|f| f.id == faction))
            .ok_or("That side did not fight the first battle.")?;
        let side = (next.factions.iter_mut().find(|f| f.id == faction))
            .ok_or("The second battle does not have that side.")?;
        let (mission, charge_distance) = task(&side.doctrine);
        side.doctrine = own.doctrine.clone();
        side.doctrine.mission = Some(mission);
        side.doctrine.charge_distance = Some(charge_distance);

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

        let mut groups = self.surviving_groups(faction, &units);
        for group in &mut groups {
            clear_task(&mut group.doctrine);
            let authored = next.groups.iter().find(|g| g.id == group.id);
            group.standing_plan = authored.and_then(|g| g.standing_plan.clone());
        }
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

    /// `faction`'s groups that still have one of `units` in them or below them. A group whose
    /// listed leader is gone has none listed, so its men choose one as they do in battle.
    fn surviving_groups(&self, faction: u32, units: &[UnitPlacement]) -> Vec<GroupDefinition> {
        let mut groups: Vec<GroupDefinition> = (self.groups.iter())
            .filter(|g| g.faction == faction)
            .cloned()
            .collect();
        loop {
            let parents: Vec<u32> = groups.iter().filter_map(|g| g.parent).collect();
            let before = groups.len();
            groups
                .retain(|g| parents.contains(&g.id) || units.iter().any(|u| u.group == Some(g.id)));
            if groups.len() == before {
                break;
            }
        }
        for g in &mut groups {
            let member = |id| units.iter().any(|u| u.id == id && u.group == Some(g.id));
            g.leader = g.leader.filter(|&id| member(id));
        }
        groups
    }
}

/// Drops the mission and charge distance set below the side, so that the side's apply.
fn clear_task(doctrine: &mut DoctrineOverrides) {
    (doctrine.mission, doctrine.charge_distance) = (None, None);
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
