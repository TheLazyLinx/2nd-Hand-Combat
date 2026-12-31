//! What a client may show of the break between two linked battles (#240).
//!
//! Invariants:
//! - A report holds the player's own force and nothing of the enemy: not his losses, nor who comes
//!   in the second battle, how many they are or where they stand.
//! - Under a restricted viewer the result of the first battle is only who won, why and how long it
//!   took, for as long as there is a second one to fight. The numbers of the player's own side stay
//!   out as well: how many of his shots hit tells what the enemy lost.

use super::{areas::DeploymentAreas, men::ManReport, regroup::Regroup, verdict::Verdict};
use crate::{
    battle::{SquadTally, CARRIED_LOSSES},
    types::*,
};
use serde::{Deserialize, Serialize};

/// What the player may choose for the second battle: where his men stand, and their doctrine and
/// plans. Sent to him as it stands and back with his changes.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    /// The doctrine of the side.
    pub doctrine: DoctrineOverrides,
    pub groups: Vec<GroupDefinition>,
    pub units: Vec<UnitPlacement>,
}

/// Who leads a squad into the second battle as it starts.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadLeader {
    pub group: u32,
    pub leader: u32,
}

/// The break as the player sees it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct RegroupReport {
    /// The side that fights on.
    pub faction: u32,
    pub result: BattleResult,
    pub verdict: Verdict,
    /// What the first battle left of its squads. Empty if the player stopped it.
    pub squads: Vec<SquadTally>,
    /// His men one by one, in ID order. Empty if he stopped it.
    pub men: Vec<ManReport>,
    /// Officer Mode: who commands the second battle. `None` when the operation is over.
    pub commander: Option<u32>,
    /// The part of a squad's losses that still weighs on it after the break.
    pub losses_weigh: f64,
    /// Groups of the deployment that did not fight the first battle.
    pub reinforcements: Vec<u32>,
    /// New men of the deployment in squads that fought, each in the place of a man taken prisoner.
    pub replacements: Vec<u32>,
    /// How many metres further east the map of the second battle lies, or west if negative.
    pub map_shift: i32,
    /// Where on that map he may put his men.
    pub deployment_areas: DeploymentAreas,
    /// The finished rifle pits there.
    pub pits: Vec<Point>,
    /// `None` when the operation is over.
    pub deployment: Option<Deployment>,
    /// Who leads each squad of `deployment` when the second battle starts: a deputy where the man
    /// listed cannot, and the leaders of fresh squads too. Empty when the operation is over.
    pub leaders: Vec<SquadLeader>,
}

impl Regroup {
    /// The result of the first battle as `viewer` may see it.
    pub fn result_for(&self, viewer: &Viewer) -> BattleResult {
        let mut result = self.result().clone();
        let goes_on = matches!(self.verdict(), Verdict::GoesOn { .. });
        if goes_on && !matches!(viewer, Viewer::AllSeeing) {
            result.factions.clear();
        }
        result
    }

    /// The second battle's men, squads and doctrine if the player changes nothing.
    pub fn deployment(&self) -> Option<Deployment> {
        let second = self.second()?;
        let units = second.units.iter().filter(|u| u.faction == self.faction);
        let groups = second.groups.iter().filter(|g| g.faction == self.faction);
        Some(Deployment {
            doctrine: second.faction(self.faction)?.doctrine.clone(),
            groups: groups.cloned().collect(),
            units: units.cloned().collect(),
        })
    }

    pub fn report(&self, viewer: &Viewer) -> RegroupReport {
        let deployment = self.deployment();
        let groups = deployment.iter().flat_map(|d| &d.groups);
        RegroupReport {
            faction: self.faction,
            result: self.result_for(viewer),
            verdict: self.verdict(),
            squads: self.squads().copied().collect(),
            men: self.men.clone(),
            commander: (self.second()).and_then(|s| s.officer_mode.as_ref()?.commander_unit_id),
            losses_weigh: CARRIED_LOSSES,
            reinforcements: groups.map(|g| g.id).filter(|&g| self.is_new(g)).collect(),
            replacements: self.newcomers(),
            map_shift: self.map_shift,
            deployment_areas: self.areas.clone(),
            pits: self.pits(),
            leaders: self.second_leaders(),
            deployment,
        }
    }
}
