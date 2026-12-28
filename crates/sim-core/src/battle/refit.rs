//! The hour between two linked battles: word goes back to the enemy's line, and a fresh unit forms
//! up and marches (owner, 28 December 2026). That is time enough to rearm, resupply and rest.
//!
//! Invariants:
//! - Every fit man has the kit, food and water he was first issued, whatever he used, lost or picked
//!   up, and has got his breath back.
//! - Nobody heals. A wound that still bled is dressed, so nobody bleeds from the last fight.
//! - Losses, morale and who commands stay as the first battle left them (`resume.rs`).

use super::{
    record::{EngagementRecord, Fate, SoldierRecord},
    setup::{place_units, ready_blades},
};
use crate::types::Scenario;

impl EngagementRecord {
    /// This record an hour later. `first` is the battle it was taken from, as authored.
    pub(crate) fn refitted(&self, first: &Scenario) -> Result<Self, String> {
        let mut issued = place_units(first)?;
        issued.iter_mut().for_each(ready_blades);
        let mut rested = self.clone();
        for man in (rested.soldiers.iter_mut()).filter(|m| m.fate == Fate::Fit) {
            let id = man.placement.id;
            let unit = (issued.iter().find(|u| u.placement.id == id))
                .ok_or_else(|| format!("Soldier #{id} did not start the first battle."))?;
            man.refit(SoldierRecord::of(unit, 0));
        }
        Ok(rested)
    }
}

impl SoldierRecord {
    fn refit(&mut self, issued: Self) {
        self.inventory = issued.inventory;
        self.weapons = issued.weapons;
        self.sustainment = issued.sustainment;
        if let (Some(now), Some(fresh)) = (self.morale.as_mut(), issued.morale) {
            now.exertion = fresh.exertion;
        }
        if let Some(wounds) = self.vitals.wounds.as_mut() {
            wounds.bleeding_rate = 0.0;
        }
    }
}

#[cfg(test)]
#[path = "refit_tests.rs"]
mod tests;
