//! A squad's status report as it is written: how its soldiers, cue, guns and orders stand at one tick
//! (ADR 0021 §8). `friendly.rs` decides when reports go, travel and arrive.
//!
//! Invariant: reads battle state only; draws no RNG.

use super::{hierarchy, queue::GroupPlanRuntime, OrderSubjects};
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
    pub plans: &'a [GroupPlanRuntime],
    pub terrain: Terrain<'a>,
    pub tick: u32,
}

pub(super) struct StatusReport {
    pub soldiers: Vec<(usize, Unit)>,
    pub cue: Option<GroupSnapshot>,
    /// `None` for a gun the squad has lost to the enemy.
    pub guns: Vec<(u32, Option<EmplacedWeaponSnapshot>)>,
    /// The orders each group is following; `None` for a group with none.
    pub orders: Vec<(u32, Option<ActiveGroupOrderSnapshot>)>,
    pub observed_tick: u32,
    pub deliver_tick: u32,
}

impl<'a> FriendlyScene<'a> {
    pub(crate) fn of(
        scenario: &'a Scenario,
        subj: &'a OrderSubjects<'_>,
        plans: &'a [GroupPlanRuntime],
        terrain: Terrain<'a>,
    ) -> Self {
        Self {
            scenario,
            units: subj.units,
            formations: subj.formations,
            mounts: subj.mounts,
            plans,
            terrain,
            tick: subj.tick,
        }
    }

    fn index_of(self, unit_id: u32) -> Option<usize> {
        self.units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
    }

    /// The orders each of `groups` is following now.
    pub(super) fn orders(
        self,
        groups: impl IntoIterator<Item = u32>,
    ) -> Vec<(u32, Option<ActiveGroupOrderSnapshot>)> {
        let of = |id| self.plans.iter().find(|p| p.group_id == id);
        groups
            .into_iter()
            .map(|id| (id, of(id).map(|p| p.to_snapshot(self.tick))))
            .collect()
    }

    /// Group `group_id` and those above it: a squad knows its own orders and its platoon's.
    pub(super) fn chain(self, group_id: Option<u32>) -> impl Iterator<Item = u32> + 'a {
        let parent = |&id: &u32| self.scenario.group(id).and_then(|g| g.parent);
        std::iter::successors(group_id, parent).take(crate::groups::ENGINE_MAX_GROUP_DEPTH + 1)
    }

    /// The groups of `faction` whose leader `in_sight` shows.
    pub(super) fn groups_in_sight(self, faction: u32, in_sight: &[bool]) -> Vec<u32> {
        let leader = |id| hierarchy::combat_effective_group_leader(self.scenario, self.units, id);
        let own = self.scenario.groups.iter().filter(|g| g.faction == faction);
        own.map(|g| g.id)
            .filter(|&id| {
                leader(id)
                    .and_then(|unit| self.index_of(unit))
                    .is_some_and(|i| in_sight[i])
            })
            .collect()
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

    /// How the squad stands now but for its orders, for the commander at `deliver_tick`. `held` tells which guns he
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
            orders: Vec::new(),
            observed_tick: self.tick,
            deliver_tick,
        }
    }
}
