//! What the first battle left of the player's own men, one by one (#241).
//!
//! Invariants:
//! - Every man of the side who started the first battle is in it exactly once, whatever became of
//!   him, so that a missing man can be accounted for.
//! - It has nobody of the enemy, and nothing the men learned of him.

use crate::{
    battle::{setup::place_units, EngagementRecord, Fate},
    groups::acting_leader,
    magazine::rounds_available,
    types::*,
};
use serde::{Deserialize, Serialize};

/// A man with less than this share of the rounds he was issued is running low.
const LOW_ROUNDS: f64 = 0.25;

/// One man of the side as the first battle left him.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ManReport {
    pub id: u32,
    pub definition_id: String,
    pub group: Option<u32>,
    /// The squad he led when the first battle began.
    pub led: Option<u32>,
    pub fate: Fate,
    /// Lightly wounded, and on his feet.
    pub walking_wounded: bool,
    /// Rounds he still has for the weapon in his hands.
    pub rounds: u32,
    pub low_on_rounds: bool,
}

/// What a man had when the first battle began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Starter {
    id: u32,
    led: Option<u32>,
    rounds: u32,
}

#[cfg(test)]
impl Starter {
    /// As if he had been issued `times` as many rounds.
    pub(super) fn issue_for_test(&mut self, times: u32) {
        self.rounds *= times;
    }
}

/// The men of `faction` in the first battle, in ID order.
pub(super) fn starters(first: &Scenario, faction: u32) -> Result<Vec<Starter>, String> {
    let units = place_units(first)?;
    let leaders: Vec<(u32, u32)> = (first.groups.iter())
        .filter_map(|g| Some((acting_leader(&first.groups, &units, g.id)?, g.id)))
        .collect();
    let own = units.iter().filter(|u| u.placement.faction == faction);
    Ok(own
        .map(|u| {
            let id = u.placement.id;
            let led = leaders.iter().find(|&&(leader, _)| leader == id);
            Starter {
                id,
                led: led.map(|&(_, group)| group),
                rounds: rounds_available(u),
            }
        })
        .collect())
}

/// Each of `starters` as `record` has him.
pub(super) fn report(record: &EngagementRecord, starters: &[Starter]) -> Vec<ManReport> {
    let man = |start: &Starter| {
        let man = record.man(start.id)?;
        Some(ManReport {
            id: start.id,
            definition_id: man.placement.definition_id.clone(),
            group: man.placement.group,
            led: start.led,
            fate: man.fate,
            walking_wounded: man.fate == Fate::Fit && man.lightly_wounded(),
            rounds: man.rounds,
            low_on_rounds: f64::from(man.rounds) < f64::from(start.rounds) * LOW_ROUNDS,
        })
    };
    starters.iter().filter_map(man).collect()
}
