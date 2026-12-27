//! The break between two linked battles (#239).
//!
//! Invariants:
//! - The result of the first battle is kept as it was, whatever follows from it.
//! - Between the battles the player may change where his men stand, and the doctrine and plans of
//!   his side. `begin_second` takes nothing else from the scenario it is given.
//! - A refused deployment changes nothing, so he can correct it and try again.

use super::{
    verdict::{judge, EndReason, Verdict},
    Operation,
};
use crate::{
    battle::{Battle, EngagementRecord, SquadTally},
    types::*,
};

/// A finished first battle, and the second one ready to start if there is to be one.
#[derive(Clone, Debug)]
pub struct Regroup {
    faction: u32,
    result: BattleResult,
    verdict: Verdict,
    /// `None` when the player stopped the battle.
    record: Option<EngagementRecord>,
    /// The second battle with the men who are left, where its author put them. `None` when the
    /// operation is over.
    deployment: Option<Scenario>,
}

impl Regroup {
    pub(super) fn after(operation: &Operation, first: &Battle) -> Result<Self, String> {
        let result = first.result().ok_or("The first battle is not over.")?;
        let faction = operation.setup.faction;
        let mut regroup = Self {
            faction,
            result: result.clone(),
            verdict: Verdict::Ends(EndReason::Stopped),
            record: None,
            deployment: None,
        };
        // A finished battle has no record only if it was stopped.
        let Ok(record) = first.engagement_record() else {
            return Ok(regroup);
        };
        let officer = operation.setup.first.officer_mode.is_some();
        regroup.verdict = judge(&record, faction, officer);
        if let Verdict::GoesOn { .. } = regroup.verdict {
            let mut second = record.muster(faction, operation.second_after(record.ticks))?;
            // What they fought for is theirs. A zone new in the second battle is as authored.
            for zone in &mut second.objective_zones {
                if record.zone_owners.iter().any(|&(id, _)| id == zone.id) {
                    zone.initial_owner = Some(faction);
                }
            }
            regroup.deployment = Some(second);
        }
        regroup.record = Some(record);
        Ok(regroup)
    }

    /// How the first battle ended.
    pub fn result(&self) -> &BattleResult {
        &self.result
    }

    pub fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// What the first battle left of the squads of the side that fights on; empty if it was stopped.
    pub fn squads(&self) -> impl Iterator<Item = &SquadTally> {
        (self.record.iter())
            .flat_map(EngagementRecord::squads)
            .filter(|s| s.faction == self.faction)
    }

    /// The second battle as it starts if the player changes nothing.
    pub fn deployment(&self) -> Option<&Scenario> {
        self.deployment.as_ref()
    }

    /// Starts the second battle as `chosen` places the men and sets their doctrine and plans.
    pub fn begin_second(&self, chosen: &Scenario) -> Result<Battle, String> {
        let (Some(record), Some(deployment)) = (&self.record, &self.deployment) else {
            return Err("The operation is over.".into());
        };
        let second = apply_choices(deployment.clone(), chosen, self.faction)?;
        let mut battle = Battle::resume(second, record, self.faction)?;
        battle.restore_pits(record);
        Ok(battle)
    }
}

/// `deployment` with what the player may choose for `faction` taken from `chosen`.
fn apply_choices(
    mut deployment: Scenario,
    chosen: &Scenario,
    faction: u32,
) -> Result<Scenario, String> {
    let own = |s: &Scenario| s.units.iter().filter(|u| u.faction == faction).count();
    if own(chosen) != own(&deployment) {
        return Err("The men deployed are not the men who are left.".into());
    }
    for unit in (deployment.units.iter_mut()).filter(|u| u.faction == faction) {
        let id = unit.id;
        let place = (chosen.units.iter().find(|u| u.id == id))
            .ok_or_else(|| format!("Soldier #{id} has not been given a place."))?;
        unit.position = place.position;
        unit.doctrine = place.doctrine.clone();
    }
    for group in (deployment.groups.iter_mut()).filter(|g| g.faction == faction) {
        let id = group.id;
        let orders = (chosen.groups.iter().find(|g| g.id == id))
            .ok_or_else(|| format!("Group #{id} is missing from the deployment."))?;
        group.doctrine = orders.doctrine.clone();
        group.standing_plan = orders.standing_plan.clone();
    }
    for side in (deployment.factions.iter_mut()).filter(|f| f.id == faction) {
        let orders = (chosen.faction(faction)).ok_or("The deployment does not have that side.")?;
        side.doctrine = orders.doctrine.clone();
    }
    Ok(deployment)
}
