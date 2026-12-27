//! What is left of both sides when a battle ends: every man's condition and equipment, every
//! squad's losses, and who commands. A linked operation builds its second battle from it (#236).
//!
//! Invariants:
//! - Read-only: taking it changes nothing in the battle and draws no RNG, so it can be taken again.
//! - Every soldier who started is in it exactly once, whatever became of him, the dead included.
//! - It describes the last tick as it ended. Losses are counted from the men themselves, and a
//!   commander lost on that tick has already been replaced: morale and the order system would only
//!   notice either on the next tick, which never comes.
//! - It holds no tick of the finished battle that could complete an action in another one. A reload
//!   or a dressing under way is recorded as finished (owner, 27 December 2026): there is time for
//!   that before the next battle. A bayonet half fixed is not on the rifle.
//! - It is omniscient. Only `squads` is meant for display, filtered by whoever shows it.

use super::Battle;
use crate::{
    definitions::WeaponId,
    earthworks::Scrape,
    inventory::{Inventory, ItemId},
    morale::{Band, Edge},
    types::*,
    unit::{SustainmentState, Unit, Vitals},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Why a battle has no record to continue from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordRefusal {
    /// The battle is still being fought.
    Running,
    /// The player stopped it, so nothing was decided.
    Stopped,
}

/// What became of a soldier, the first that applies.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Fate {
    Killed,
    Incapacitated,
    Fled,
    Surrendered,
    /// On the field and unhurt enough to act, but his nerve is gone.
    Broken,
    /// Able to fight on, shaken and walking wounded men included.
    Fit,
}

impl Fate {
    fn of(u: &Unit) -> Self {
        if u.is_dead() {
            Self::Killed
        } else if u.is_incapacitated() {
            Self::Incapacitated
        } else if u.is_fled() {
            Self::Fled
        } else if u.is_surrendered() {
            Self::Surrendered
        } else if u.is_broken() {
            Self::Broken
        } else {
            Self::Fit
        }
    }
}

/// One carried weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WeaponRecord {
    pub entry_id: u32,
    pub weapon: WeaponId,
    pub loaded: u32,
    /// The bayonet on it, unless he was still fixing it.
    pub bayonet: Option<ItemId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoraleRecord {
    pub morale: f64,
    pub band: Band,
    pub exertion: f64,
    /// Share of his squad fallen when he rallied; `None` if he never did or has been calm since.
    pub rallied_at_share: Option<f64>,
}

/// One soldier as the battle left him.
#[derive(Clone, Debug)]
pub(crate) struct SoldierRecord {
    /// As he was placed: type, squad, training, experience and his own doctrine.
    pub placement: UnitPlacement,
    pub fate: Fate,
    pub vitals: Vitals,
    pub sustainment: SustainmentState,
    /// What he carries, loose rounds included; rounds in a magazine are in `weapons`.
    pub inventory: Inventory,
    pub weapons: Vec<WeaponRecord>,
    /// All his rounds for the weapon in his hands, loaded or not.
    pub rounds: u32,
    pub morale: Option<MoraleRecord>,
}

impl SoldierRecord {
    pub(super) fn of(u: &Unit, tick: u32) -> Self {
        Self {
            placement: u.placement.clone(),
            fate: Fate::of(u),
            vitals: u.vitals,
            sustainment: u.sustainment,
            inventory: u.inventory.clone(),
            weapons: (u.combat.weapons.iter())
                .map(|w| WeaponRecord {
                    entry_id: w.entry_id,
                    weapon: w.weapon,
                    loaded: w.loaded,
                    bayonet: w.bayonet.filter(|_| w.bayonet_ready <= tick),
                })
                .collect(),
            rounds: crate::magazine::rounds_available(u),
            morale: u.morale.as_ref().map(|m| MoraleRecord {
                morale: m.morale,
                band: m.band,
                exertion: m.exertion,
                rallied_at_share: m.rallied.map(|r| r.share_fallen),
            }),
        }
    }

    pub(crate) fn lightly_wounded(&self) -> bool {
        let injury = self.vitals.wounds.map(|w| w.injury);
        injury == Some(InjuryState::LightlyWounded)
    }
}

/// The direct members of one group at the end of a battle, or of one side's men in no group.
/// Every man who started is in exactly one of `fit`, `broken`, `killed`, `incapacitated`, `fled`
/// and `surrendered`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadTally {
    pub faction: u32,
    pub group: Option<u32>,
    /// Who leads the group now; `None` when nobody is left to.
    pub leader: Option<u32>,
    /// Men it started the battle with.
    pub started: u32,
    pub fit: u32,
    /// Of the fit men, those with a light wound.
    pub fit_wounded: u32,
    /// Of the fit men, those neither Steady nor Shaken (ADR 0014 §6).
    pub fit_wary: u32,
    /// Of the fit men, those Shaken.
    pub fit_shaken: u32,
    pub broken: u32,
    pub killed: u32,
    pub incapacitated: u32,
    pub fled: u32,
    pub surrendered: u32,
}

impl SquadTally {
    /// Men lost to it for good, as `morale/system/attrition.rs` counts them: dead or
    /// incapacitated, not those who ran or surrendered.
    pub fn fallen(&self) -> u32 {
        self.killed + self.incapacitated
    }

    fn add(&mut self, man: &SoldierRecord) {
        self.started += 1;
        match man.fate {
            Fate::Killed => self.killed += 1,
            Fate::Incapacitated => self.incapacitated += 1,
            Fate::Fled => self.fled += 1,
            Fate::Surrendered => self.surrendered += 1,
            Fate::Broken => self.broken += 1,
            Fate::Fit => {
                self.fit += 1;
                self.fit_wounded += u32::from(man.lightly_wounded());
                let band = man.morale.map(|m| m.band);
                self.fit_wary += u32::from(band == Some(Band::Wary));
                self.fit_shaken += u32::from(band == Some(Band::Shaken));
            }
        }
    }
}

/// A finished battle as its survivors leave it. Take it with `Battle::engagement_record`.
#[derive(Clone, Debug)]
pub struct EngagementRecord {
    result: BattleResult,
    /// How long the battle lasted.
    pub(crate) ticks: u32,
    /// Who owns each objective zone, by zone ID.
    pub(crate) zone_owners: Vec<(u32, Option<u32>)>,
    /// Every rifle pit, half dug ones included, by cell.
    pub(crate) scrapes: Vec<Scrape>,
    /// Both sides and their groups as the battle was set up, for the doctrine men inherit.
    pub(super) factions: Vec<FactionDefinition>,
    pub(crate) groups: Vec<GroupDefinition>,
    /// Every soldier who started, in ID order.
    pub(super) soldiers: Vec<SoldierRecord>,
    squads: Vec<SquadTally>,
    /// Map edge each side runs toward, as chosen when the battle began.
    pub(super) retreat_edges: Vec<(u32, Edge)>,
    /// Officer Mode: who commands now, and his effective experience.
    pub(crate) commander: Option<(u32, OfficerExperience)>,
}

impl EngagementRecord {
    pub fn result(&self) -> &BattleResult {
        &self.result
    }

    /// Every group of the scenario, then any men in no group, by side and group ID.
    pub fn squads(&self) -> &[SquadTally] {
        &self.squads
    }

    pub(crate) fn man(&self, id: u32) -> Option<&SoldierRecord> {
        self.soldiers.iter().find(|s| s.placement.id == id)
    }

    /// Unit vector the way `faction` faces while it knows of no enemy: away from its own edge.
    pub(crate) fn front(&self, faction: u32) -> Option<(f64, f64)> {
        let (_, edge) = self.retreat_edges.iter().find(|(f, _)| *f == faction)?;
        let (x, y) = edge.direction();
        Some((-x, -y))
    }
}

impl Battle {
    /// The survivors, losses and equipment both sides leave this battle with. Refused while it is
    /// being fought and after the player stopped it.
    pub fn engagement_record(&self) -> Result<EngagementRecord, RecordRefusal> {
        let result = self.result.clone().ok_or(RecordRefusal::Running)?;
        if result.reason == ResultReason::Stopped {
            return Err(RecordRefusal::Stopped);
        }
        let mut units = self.units.clone();
        crate::wounds::dressing::finish_all(&mut units, self.tick);
        for u in units.iter_mut().filter(|u| u.is_combat_effective()) {
            crate::magazine::finish_reload(u, self.tick);
        }
        let soldiers: Vec<SoldierRecord> = (units.iter())
            .map(|u| SoldierRecord::of(u, self.tick))
            .collect();
        Ok(EngagementRecord {
            result,
            ticks: self.tick,
            zone_owners: self.objectives.owners(),
            scrapes: self.earthworks.scrapes().to_vec(),
            factions: self.scenario.factions.clone(),
            groups: self.scenario.groups.clone(),
            squads: self.tally_squads(&soldiers, &units),
            soldiers,
            retreat_edges: self.morale.retreat_edges().to_vec(),
            commander: self.orders.commander_now(&self.scenario, &units),
        })
    }

    fn tally_squads(&self, soldiers: &[SoldierRecord], units: &[Unit]) -> Vec<SquadTally> {
        // `None` sorts first; a side's men in no group belong after its squads.
        let key = |faction: u32, group: Option<u32>| (faction, group.is_none(), group);
        let groups = &self.scenario.groups;
        let empty = |faction, group| SquadTally {
            faction,
            group,
            leader: group.and_then(|id| crate::groups::acting_leader(groups, units, id)),
            ..Default::default()
        };
        let mut squads: BTreeMap<_, SquadTally> = (self.scenario.groups.iter())
            .map(|g| (key(g.faction, Some(g.id)), empty(g.faction, Some(g.id))))
            .collect();
        for man in soldiers {
            let (faction, group) = (man.placement.faction, man.placement.group);
            squads
                .entry(key(faction, group))
                .or_insert_with(|| empty(faction, group))
                .add(man);
        }
        squads.into_values().collect()
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
