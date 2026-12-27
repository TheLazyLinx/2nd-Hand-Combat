//! The break between two linked battles (#239).
//!
//! Invariants:
//! - The result of the first battle is kept as it was, whatever follows from it.
//! - Between the battles the player may change where his men stand, and the doctrine and plans of
//!   his side. A `Deployment` holds nothing of the enemy, and `begin_second` takes nothing else
//!   from it.
//! - A refused deployment changes nothing, so he can correct it and try again.

use super::{
    areas::DeploymentAreas,
    ground::Ground,
    men::{self, ManReport},
    report::{Deployment, PitReport},
    verdict::{judge, EndReason, Verdict},
    Operation,
};
use crate::{
    battle::{Battle, EngagementRecord, SquadTally},
    earthworks::{Scrape, ScrapeCover},
    types::*,
};

/// A finished first battle, and the second one ready to start if there is to be one.
#[derive(Clone, Debug)]
pub struct Regroup {
    pub(super) faction: u32,
    pub(super) map_shift: i32,
    pub(super) areas: DeploymentAreas,
    ground: Ground,
    /// The side's own men as they came out of the first battle; none if it was stopped.
    pub(super) men: Vec<ManReport>,
    result: BattleResult,
    verdict: Verdict,
    /// `None` when the player stopped the battle.
    record: Option<EngagementRecord>,
    /// The second battle with the men who are left, where its author put them. `None` when the
    /// operation is over.
    second: Option<Scenario>,
}

impl Regroup {
    pub(super) fn after(operation: &Operation, first: &Battle) -> Result<Self, String> {
        let result = first.result().ok_or("The first battle is not over.")?;
        let faction = operation.setup.faction;
        let mut regroup = Self {
            faction,
            map_shift: operation.setup.map_shift,
            men: Vec::new(),
            areas: operation.setup.deployment_areas.clone(),
            ground: operation.ground,
            result: result.clone(),
            verdict: Verdict::Ends {
                reason: EndReason::Stopped,
            },
            record: None,
            second: None,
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
            regroup.second = Some(second);
        }
        regroup.men = men::report(&record, &operation.starters);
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

    /// The finished rifle pits in the ground the side holds, those the enemy dug included. Pits
    /// elsewhere stay out of it: they would tell where the enemy has been.
    pub(super) fn pits(&self) -> Vec<PitReport> {
        let Some((record, front)) =
            (self.record.as_ref()).and_then(|r| Some((r, r.front(self.faction)?)))
        else {
            return Vec::new();
        };
        let pit = |(cell, cover): (usize, ScrapeCover)| {
            let position = self.ground.place(cell)?;
            let ahead = Point {
                x: position.x + front.0,
                y: position.y + front.1,
            };
            self.areas.contain(position).then(|| PitReport {
                position,
                covers_front: cover.shields_from(position, ahead),
            })
        };
        let finished = record.scrapes.iter().filter_map(Scrape::finished);
        finished.filter_map(pit).collect()
    }

    /// The second battle as it starts if the player changes nothing, with the enemy in it: not for
    /// his eyes. He gets `deployment`.
    pub fn second(&self) -> Option<&Scenario> {
        self.second.as_ref()
    }

    /// Whether `group` joins only now: its men are reinforcements.
    pub(super) fn is_new(&self, group: u32) -> bool {
        let old = |r: &EngagementRecord| r.groups.iter().any(|g| g.id == group);
        !self.record.as_ref().is_some_and(old)
    }

    /// Starts the second battle as `chosen` places the men and sets their doctrine and plans.
    pub fn begin_second(&self, chosen: &Deployment) -> Result<Battle, String> {
        let (Some(record), Some(second)) = (&self.record, &self.second) else {
            return Err("The operation is over.".into());
        };
        let second = apply_choices(second.clone(), chosen, self.faction)?;
        // Before anything that looks at the enemy too, so that no other refusal gives him away.
        self.areas.admit(&second, self.faction)?;
        let mut battle = Battle::resume(second, record, self.faction)?;
        battle.restore_pits(record, |cell| self.ground.moved(cell));
        Ok(battle)
    }
}

/// `second` with what the player may choose for `faction` taken from `chosen`.
fn apply_choices(
    mut second: Scenario,
    chosen: &Deployment,
    faction: u32,
) -> Result<Scenario, String> {
    let men = second.units.iter().filter(|u| u.faction == faction).count();
    if chosen.units.len() != men {
        return Err("The men deployed are not the men who are left.".into());
    }
    for unit in (second.units.iter_mut()).filter(|u| u.faction == faction) {
        let id = unit.id;
        let place = (chosen.units.iter().find(|u| u.id == id))
            .ok_or_else(|| format!("Soldier #{id} has not been given a place."))?;
        unit.position = place.position;
        unit.doctrine = place.doctrine.clone();
    }
    for group in (second.groups.iter_mut()).filter(|g| g.faction == faction) {
        let id = group.id;
        let orders = (chosen.groups.iter().find(|g| g.id == id))
            .ok_or_else(|| format!("Group #{id} is missing from the deployment."))?;
        group.doctrine = orders.doctrine.clone();
        group.standing_plan = orders.standing_plan.clone();
    }
    for side in (second.factions.iter_mut()).filter(|f| f.id == faction) {
        side.doctrine = chosen.doctrine.clone();
    }
    Ok(second)
}
