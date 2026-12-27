//! Starting the second of two linked battles with the survivors of the first (#238).
//!
//! Invariants:
//! - Exactly the men the record calls fit fight on, each with the wounds, rounds, supplies and fatigue
//!   he had. Nobody heals, rearms or rests beyond the reload or dressing he had begun, and nobody
//!   comes back. Reinforcements, in squads of their own, start fresh.
//! - The break is quiet, so the men have calmed down as far as their squad's losses let them
//!   (`MoraleSystem::calm`). Nobody starts the second battle at the worst moment of the first.
//! - Carried state is in place before any system that reads the soldiers is built.
//! - Whatever belonged to the first fight is gone: orders, targets, reports, routes, suppression and
//!   timers.
//! - A refusal leaves the record as it was, so the player can correct the deployment.

use super::{
    record::{EngagementRecord, SoldierRecord},
    setup::{accept, place_units, ready_blades},
    Battle,
};
use crate::{
    morale::Rallied,
    types::*,
    unit::{CombatState, Unit},
    validation::validate_skirmish_scenario,
};

/// How much of a squad's losses in the first battle still weighs on it in the second. Losses in
/// the second count in full. Provisional: the owner decided on 27 December 2026 that losses matter
/// less after a regroup, and the trials in #244 gave no reason to move this from a half.
pub(crate) const CARRIED_LOSSES: f64 = 0.5;

impl Battle {
    /// The battle `scenario`, fought on `faction`'s side by the men `record` left fit. It comes from
    /// `EngagementRecord::muster`, after any change to their places, doctrine and plans.
    pub fn resume(
        mut scenario: Scenario,
        record: &EngagementRecord,
        faction: u32,
    ) -> Result<Self, String> {
        for unit in scenario.units.iter_mut().filter(|u| u.faction == faction) {
            record.is_fresh(unit)?;
            if let Some(man) = record.fit_man(unit) {
                *unit = UnitPlacement {
                    doctrine: unit.doctrine.clone(),
                    ..man.placement_at(unit.position)
                };
            }
        }
        for man in record.fit_men(faction) {
            let id = man.placement.id;
            if scenario.units.iter().all(|u| u.id != id) {
                return Err(format!("Soldier #{id} has not been given a place."));
            }
        }
        record.appoint_commander(faction, &mut scenario)?;
        accept(&validate_skirmish_scenario(&scenario, true))?;

        let mut units = place_units(&scenario)?;
        for unit in &mut units {
            let carried = unit.placement.faction == faction;
            match record.fit_man(&unit.placement).filter(|_| carried) {
                Some(man) => man.restore(unit),
                None => ready_blades(unit),
            }
        }
        let mut battle = Self::assemble(scenario, units);
        battle.restore_side(record, faction);
        Ok(battle)
    }

    /// Puts the rifle pits of `record` back, for whoever lies in them now, each in the cell of this
    /// map that `moved` gives for its old one. For a battle over the same ground.
    pub(crate) fn restore_pits(
        &mut self,
        record: &EngagementRecord,
        moved: impl Fn(usize) -> Option<usize>,
    ) {
        self.earthworks.restore(&record.scrapes, moved);
        let terrain = self.terrain.view(&self.scenario.map);
        self.earthworks.refresh_cover(&mut self.units, terrain);
    }

    /// What `faction` brings beyond its men: its squads' losses, its retreat edge, and the
    /// experience its commander has in his place.
    fn restore_side(&mut self, record: &EngagementRecord, faction: u32) {
        let squads: Vec<(u32, u32, f64)> = (record.squads().iter())
            .filter(|s| s.faction == faction)
            .filter_map(|s| {
                let fallen = f64::from(s.fallen()) * CARRIED_LOSSES;
                Some((s.group?, s.started, fallen))
            })
            .collect();
        let edge = record.retreat_edges.iter().find(|(f, _)| *f == faction);
        if let Some(&(_, edge)) = edge {
            self.morale.restore(faction, edge, &squads);
            self.morale.calm(&mut self.units, faction);
        }
        let commands = (self.orders.config()).is_some_and(|c| c.player_faction == faction);
        if let Some((_, experience)) = record.commander.filter(|_| commands) {
            self.orders.resume_command(experience);
        }
    }
}

impl EngagementRecord {
    /// The record of `unit`, if he is still fit.
    fn fit_man(&self, unit: &UnitPlacement) -> Option<&SoldierRecord> {
        self.fit_men(unit.faction)
            .find(|m| m.placement.id == unit.id)
    }
}

impl SoldierRecord {
    /// Puts the man in `unit`, fresh from his placement, in the state the first battle left him in.
    fn restore(&self, unit: &mut Unit) {
        unit.vitals = self.vitals;
        unit.sustainment = self.sustainment;
        unit.inventory = self.inventory.clone();
        unit.combat = CombatState::from_inventory(&self.inventory);
        for w in &self.weapons {
            let mut states = unit.combat.weapons.iter_mut();
            if let Some(state) = states.find(|s| s.entry_id == w.entry_id) {
                state.loaded = w.loaded;
                state.bayonet = w.bayonet;
            }
        }
        if let (Some(m), Some(was)) = (unit.morale.as_mut(), self.morale) {
            (m.morale, m.band, m.exertion) = (was.morale, was.band, was.exertion);
            // His squad's losses weigh less now, so those he had taken in when he rallied do too.
            m.rallied = was.rallied_at_share.map(|share| Rallied {
                tick: 0,
                share_fallen: share * CARRIED_LOSSES,
            });
        }
    }
}

#[cfg(test)]
#[path = "resume_tests.rs"]
mod tests;
