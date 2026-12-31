//! What the first battle left of the player's own men, one by one (#241).
//!
//! Invariants:
//! - Every man of the side who started the first battle is in it exactly once, whatever became of
//!   him, so that a missing man can be accounted for.
//! - It has nobody of the enemy, and nothing the men learned of him.

use crate::{
    battle::{setup::place_units, EngagementRecord, Fate},
    groups::acting_leader,
    types::*,
};
use serde::{Deserialize, Serialize};

/// One man of the side as the first battle left him.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ManReport {
    pub id: u32,
    pub definition_id: String,
    pub group: Option<u32>,
    /// The squad he led in the first battle, from the start or after taking it over.
    pub led: Option<u32>,
    pub fate: Fate,
    /// Lightly wounded, and on his feet.
    pub walking_wounded: bool,
}

/// What a man had when the first battle began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Starter {
    id: u32,
    led: Option<u32>,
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
            }
        })
        .collect())
}

/// Each of `starters` as `record` has him, with `led_by` giving who led each squad in turn.
pub(super) fn report<'a>(
    record: &EngagementRecord,
    starters: &[Starter],
    led_by: impl Fn(u32) -> &'a [u32],
) -> Vec<ManReport> {
    let man = |start: &Starter| {
        let man = record.man(start.id)?;
        let group = man.placement.group;
        let took_over = group.filter(|&g| led_by(g).contains(&start.id));
        Some(ManReport {
            id: start.id,
            definition_id: man.placement.definition_id.clone(),
            group,
            led: start.led.or(took_over),
            fate: man.fate,
            walking_wounded: man.fate == Fate::Fit && man.lightly_wounded(),
        })
    };
    starters.iter().filter_map(man).collect()
}
