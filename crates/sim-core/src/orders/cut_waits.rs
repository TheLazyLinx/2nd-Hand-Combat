//! Standing plans that wait on a squad which no longer exists, wiped out in an earlier battle.
//!
//! Word from a missing squad never comes, so a squad waiting for it goes on with what it is doing
//! and never starts the next step. The same holds for a squad waiting on that one in turn. A
//! contingency that waits on a missing squad never fires, so it is dropped.

use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

/// The first of `steps` that ends only on word that `never` comes.
fn stuck_at(steps: &[OrderStep], never: impl Fn(u32, u32) -> bool) -> Option<usize> {
    steps.iter().position(|step| match step.advance_when {
        StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } => never(group_id, step_index),
        _ => false,
    })
}

/// Ends `steps` with the one that would never complete, which then waits for nothing.
fn cut(steps: &mut Vec<OrderStep>, never: impl Fn(u32, u32) -> bool) {
    if let Some(at) = stuck_at(steps, never) {
        steps.truncate(at + 1);
        steps[at].advance_when = StepCompletion::Immediate;
    }
}

/// Cuts the standing plans of `faction`'s squads in `groups` short where they wait on a squad that
/// is not among them. A wait on a squad that is there but has no such step is left for validation.
pub(crate) fn cut_waits_on_the_missing(groups: &mut [GroupDefinition], faction: u32) {
    let present: BTreeSet<u32> = groups.iter().map(|g| g.id).collect();
    // The first main-plan step of each squad that never completes.
    let mut stuck: BTreeMap<u32, usize> = BTreeMap::new();
    let never = |stuck: &BTreeMap<u32, usize>, group: u32, step: u32| {
        !present.contains(&group) || stuck.get(&group).is_some_and(|&at| step as usize >= at)
    };
    // Every round moves some squad's stuck step earlier, so the rounds come to an end.
    loop {
        let before = stuck.clone();
        for g in groups.iter().filter(|g| g.faction == faction) {
            let steps = g.standing_plan.as_ref().map_or(&[][..], |p| &p.steps);
            if let Some(at) = stuck_at(steps, |group, step| never(&stuck, group, step)) {
                stuck.insert(g.id, at);
            }
        }
        if stuck == before {
            break;
        }
    }
    let never = |group, step| never(&stuck, group, step);
    for g in groups.iter_mut().filter(|g| g.faction == faction) {
        let Some(plan) = &mut g.standing_plan else {
            continue;
        };
        cut(&mut plan.steps, never);
        plan.contingencies.retain(|branch| match branch.trigger {
            ContingencyTrigger::GroupStepCompleted {
                group_id,
                step_index,
            } => !never(group_id, step_index),
            _ => true,
        });
        for branch in &mut plan.contingencies {
            cut(&mut branch.steps, never);
        }
    }
}

#[cfg(test)]
#[path = "cut_waits_tests.rs"]
mod tests;
