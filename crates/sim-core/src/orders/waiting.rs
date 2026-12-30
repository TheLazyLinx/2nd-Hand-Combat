//! Whether the order system will still act without anything happening on the field: an order or a
//! report on its way, or a plan waiting on a clock (`battle/stalemate.rs`).

use super::{queue::GroupPlanRuntime, OrderSystem};
use crate::{types::*, unit::Unit};

impl OrderSystem {
    /// True while orders alone may still change the battle: the player's officer has men to give one
    /// to, or one already given is still `due`.
    pub(crate) fn awaiting_time(&self, scenario: &Scenario, units: &[Unit], tick: u32) -> bool {
        let commands = self.active_commander_id.and(self.config.as_ref());
        commands.is_some_and(|c| !crate::results::last_man_standing(units, c.player_faction))
            || self.due(scenario, units, tick)
    }

    /// True while an order is queued or in transit, or an able squad's plan waits on time.
    pub(crate) fn due(&self, scenario: &Scenario, units: &[Unit], tick: u32) -> bool {
        !self.queued.is_empty()
            || !self.in_transit.is_empty()
            || !self.pending_standing_plans.is_empty()
            || self.group_orders.iter().any(|plan| {
                plan.waits_on_clock(tick) && {
                    let subtree = crate::groups::group_subtree_ids(&scenario.groups, plan.group_id);
                    units.iter().any(|u| {
                        u.placement.group.is_some_and(|g| subtree.contains(&g))
                            && u.is_combat_effective()
                    })
                }
            })
    }
}

impl GroupPlanRuntime {
    /// Whether time alone will bring this plan's step or an unfired Plan B/C on: a timed step, word
    /// of another squad's step on its way, or a pinned or out-of-contact count that is running.
    fn waits_on_clock(&self, tick: u32) -> bool {
        if self.cancelled {
            return false;
        }
        let timed_step = self.steps.get(self.step_index).is_some_and(|step| {
            let last = self.step_index + 1 >= self.steps.len();
            let settled = last
                && (self.active_branch.is_some() || self.main_steps_completed > self.step_index);
            matches!(step.advance_when, StepCompletion::AfterSeconds { .. }) && !settled
        });
        let running_trigger = !self.contingency_fired
            && self
                .contingencies
                .iter()
                .any(|branch| match branch.trigger {
                    ContingencyTrigger::PinnedForSeconds { .. } => self.pinned_streak_ticks > 0,
                    ContingencyTrigger::OfficerContactLostSeconds { .. } => {
                        self.last_officer_contact_tick < tick
                    }
                    _ => false,
                });
        timed_step
            || running_trigger
            || self
                .step_reports
                .iter()
                .any(|&(_, _, deliver)| deliver > tick)
    }
}
