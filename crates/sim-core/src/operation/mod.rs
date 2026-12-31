//! Two linked battles over the same ground, in which the survivors of the first fight the second
//! (#236, #239).
//!
//! `Operation` holds both battles as authored. `begin` starts the first, `regroup` reads it once it
//! is over, and `Regroup::begin_second` starts the second. No step needs a browser.
//!
//! Invariants:
//! - The setup never changes, so `begin` always gives the same fresh first battle.
//! - The second battle depends on the setup, on what the first one left (`EngagementRecord`), and on
//!   what the player may change in the break. The enemy depends on the setup alone: he has the time to
//!   come in full, however long the first battle took and whatever it cost.
//! - Nothing here assumes which side attacks first.
//! - These rules are for linked battles only. A battle inside an operation is decided by the same
//!   rules as any other (`results.rs`).

mod areas;
mod ground;
mod men;
mod regroup;
mod report;
mod verdict;

#[cfg(test)]
mod area_tests;
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod ground_tests;
#[cfg(test)]
mod pit_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod tests;

pub use areas::{DeploymentArea, DeploymentAreas};
pub use men::ManReport;
pub use regroup::Regroup;
pub use report::{Deployment, RegroupReport, SquadLeader};
pub use verdict::{EndReason, Verdict};

use crate::{
    battle::{setup::accept, Battle},
    types::*,
    validation::validate_skirmish_scenario,
};
use ground::Ground;
use serde::{Deserialize, Serialize};

/// An operation as its author wrote it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OperationSetup {
    /// The side whose survivors fight both battles. In Officer Mode, the player's.
    pub faction: u32,
    /// The first battle. Its seed and Officer Mode setting are the operation's.
    pub first: Scenario,
    /// Where the men of `faction` may stand when the first battle starts, on its map, under the rules
    /// of `deployment_areas`. Empty if the player may not move them.
    #[serde(default)]
    pub start_areas: DeploymentAreas,
    /// The second battle, on the same ground or some of it (`map_shift`), with a place for every man
    /// of `faction` who fights the first. Its other men of that side are reinforcements, in new
    /// squads. The enemy is a new force.
    pub second: Scenario,
    /// How many metres further east the second map lies than the first, or west if negative: a point
    /// at `x` on the first is at `x - map_shift` on the second. What both show must be the same.
    #[serde(default)]
    pub map_shift: i32,
    /// Where the men of `faction` may stand when the second battle starts, on its map. All of them
    /// are in these areas as authored, and no enemy is.
    pub deployment_areas: DeploymentAreas,
}

/// A built-in operation, as the player chooses it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OperationPreset {
    pub id: String,
    pub name: String,
    /// The briefing before the first battle.
    pub description: String,
    pub setup: OperationSetup,
    /// The plans for the first battle that the player chooses from, the first unless he picks
    /// another. Empty if the setup's own is the only one.
    pub plans: Vec<OperationPlan>,
    /// Those for the second battle, which he chooses from in the break, in the same way.
    pub second_plans: Vec<OperationPlan>,
}

/// One way for the side to fight a battle.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OperationPlan {
    pub name: String,
    /// What the squads will do, in a sentence or two.
    pub description: String,
    /// The standing plans it gives. A group of the side not listed keeps the setup's.
    pub squads: Vec<SquadPlan>,
}

/// The standing plan of one group.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadPlan {
    pub group: u32,
    pub plan: OrderPlan,
}

/// A checked operation.
#[derive(Clone, Debug)]
pub struct Operation {
    setup: OperationSetup,
    ground: Ground,
    starters: Vec<men::Starter>,
}

impl Operation {
    /// Refuses a setup whose second battle could turn out not to be playable.
    pub fn new(mut setup: OperationSetup) -> Result<Self, String> {
        let commanded = setup.first.officer_mode.as_ref().map(|c| c.player_faction);
        if commanded.is_some_and(|f| f != setup.faction) {
            return Err("The player must command the side that fights both battles.".into());
        }
        setup.second.officer_mode = setup.first.officer_mode.clone();
        setup.second.seed = stage_seed(setup.first.seed, 1);
        check_men(&setup)?;
        let ground = Ground::new(&setup.first.map, &setup.second.map, setup.map_shift);
        let mut operation = Self {
            setup,
            ground,
            starters: Vec::new(),
        };
        let in_battle = |which: &str, e: String| format!("{which} battle: {e}");
        accept(&validate_skirmish_scenario(&operation.setup.first, true))
            .map_err(|e| in_battle("First", e))?;
        accept(&validate_skirmish_scenario(&operation.setup.second, true))
            .map_err(|e| in_battle("Second", e))?;
        // Last, because these take both battles to be sound.
        let OperationSetup { first, second, .. } = &operation.setup;
        ground.check(&first.map, &second.map)?;
        let start = &operation.setup.start_areas;
        if !start.0.is_empty() {
            (start.check(first, operation.setup.faction)).map_err(|e| in_battle("First", e))?;
        }
        let areas = &operation.setup.deployment_areas;
        areas.check(second, operation.setup.faction)?;
        operation.starters = men::starters(first, operation.setup.faction)?;
        Ok(operation)
    }

    pub fn faction(&self) -> u32 {
        self.setup.faction
    }

    /// The first battle, fresh. Call it again to try the operation again.
    pub fn begin(&self) -> Result<Battle, String> {
        Battle::new(self.setup.first.clone())
    }

    /// What follows from `first`, the first battle, now over.
    pub fn regroup(&self, first: &Battle) -> Result<Regroup, String> {
        Regroup::after(self, first)
    }
}

/// The seed of battle number `stage` (the first is 0 and keeps the operation's own), from that seed
/// alone: how many random numbers the first battle drew makes no difference. Different seeds stay
/// different.
fn stage_seed(seed: u32, stage: u32) -> u32 {
    // MurmurHash3's finalizer, which mixes every bit and loses none.
    let mut z = seed.wrapping_add(stage.wrapping_mul(0x9e37_79b9));
    z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
    z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
    z ^ (z >> 16)
}

/// Every man of the side has a place in the second battle, and nobody else in it shares an ID with a
/// man of the first, so that no newcomer can be taken for him.
fn check_men(setup: &OperationSetup) -> Result<(), String> {
    let own = |u: &&UnitPlacement| u.faction == setup.faction;
    let in_first = |id: u32| setup.first.units.iter().find(|u| u.id == id);
    for man in setup.first.units.iter().filter(own) {
        let id = man.id;
        if !setup.second.units.iter().filter(own).any(|u| u.id == id) {
            return Err(format!("The second battle has no place for soldier #{id}."));
        }
    }
    for unit in &setup.second.units {
        let id = unit.id;
        let old = in_first(id);
        if old.is_some_and(|o| !(own(&o) && own(&unit))) {
            return Err(format!("Soldier #{id} is two different men."));
        }
        let old_squad = |g: u32| {
            let mut groups = setup.first.groups.iter();
            groups.any(|old| old.id == g && old.faction == setup.faction)
        };
        if old.is_none() && own(&unit) && unit.group.is_none_or(old_squad) {
            return Err(format!(
                "Soldier #{id} is a reinforcement and must be in a new squad."
            ));
        }
    }
    Ok(())
}
