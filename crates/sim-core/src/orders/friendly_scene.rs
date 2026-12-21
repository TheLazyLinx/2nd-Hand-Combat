//! A squad's status report as it is written: how its soldiers, cue and guns stand at one tick
//! (ADR 0021 §8). `friendly.rs` decides when reports go, travel and arrive.
//!
//! Invariant: reads battle state only; draws no RNG.

use super::OrderSubjects;
use crate::{
    formations::FormationSystem, mounts::MountSystem, terrain::Terrain, types::*, unit::Unit,
};

/// The battle state a report or a look is taken from.
#[derive(Clone, Copy)]
pub(crate) struct FriendlyScene<'a> {
    pub scenario: &'a Scenario,
    pub units: &'a [Unit],
    pub formations: &'a FormationSystem,
    pub mounts: &'a MountSystem,
    pub terrain: Terrain<'a>,
    pub tick: u32,
}

pub(super) struct StatusReport {
    pub soldiers: Vec<(usize, Unit)>,
    pub cue: Option<GroupSnapshot>,
    /// `None` for a gun the squad has lost to the enemy.
    pub guns: Vec<(u32, Option<EmplacedWeaponSnapshot>)>,
    pub observed_tick: u32,
    pub deliver_tick: u32,
}

impl<'a> FriendlyScene<'a> {
    pub(crate) fn of(
        scenario: &'a Scenario,
        subj: &'a OrderSubjects<'_>,
        terrain: Terrain<'a>,
    ) -> Self {
        Self {
            scenario,
            units: subj.units,
            formations: subj.formations,
            mounts: subj.mounts,
            terrain,
            tick: subj.tick,
        }
    }

    fn index_of(self, unit_id: u32) -> Option<usize> {
        self.units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
    }

    pub(super) fn leader_in_sight(self, cue: &GroupSnapshot, in_sight: &[bool]) -> bool {
        cue.leader_id
            .and_then(|id| self.index_of(id))
            .is_some_and(|i| in_sight[i])
    }

    /// Who sends the squad's word: its acting leader, else its first man fit to act. Never the
    /// commander, who leads some squads himself.
    pub(super) fn sender(
        self,
        group_id: Option<u32>,
        members: &[usize],
        cmd: usize,
    ) -> Option<usize> {
        let fit = |&i: &usize| i != cmd && self.units[i].is_combat_effective();
        group_id
            .and_then(|g| crate::groups::acting_leader(&self.scenario.groups, self.units, g))
            .and_then(|id| self.index_of(id))
            .filter(fit)
            .or_else(|| members.iter().copied().find(fit))
    }

    /// How the squad stands now, for the commander at `deliver_tick`. `held` tells which guns he
    /// last knew in its hands.
    pub(super) fn report(
        self,
        group_id: Option<u32>,
        members: &[usize],
        faction: u32,
        deliver_tick: u32,
        held: &dyn Fn(u32) -> bool,
    ) -> StatusReport {
        StatusReport {
            soldiers: members
                .iter()
                .map(|&i| (i, self.units[i].clone()))
                .collect(),
            cue: group_id.and_then(|g| self.formations.cue(g, self.units, self.tick)),
            guns: self
                .mounts
                .guns_reported_by(group_id, held, self.units, faction, self.tick),
            observed_tick: self.tick,
            deliver_tick,
        }
    }
}
