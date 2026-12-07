//! Validation of plans that wait on another squad's step (ADR 0024 §2a): self-reference, unknown
//! or hostile groups, steps the named group's plan does not have, and loops of main-plan steps
//! waiting on each other are refused with player-facing messages. Live orders are checked against
//! the plan the named group will be following (`OrderSystem::plan_steps_of`).

use super::OrderSystem;
use crate::types::*;
use std::collections::BTreeSet;

/// The main-plan steps of the plan `group_id` follows, as the validator sees it.
pub(crate) type PlanLookup<'a> = dyn Fn(u32) -> Option<&'a [OrderStep]> + 'a;

impl OrderSystem {
    /// The plan `group_id` will be following once the orders already issued arrive: its latest
    /// queued or in-transit plan, else its running main plan, else its standing plan.
    pub(super) fn plan_steps_of(&self, group_id: u32) -> Option<&[OrderStep]> {
        fn issued(o: &CommandOrder, group_id: u32) -> Option<&OrderPlan> {
            matches!(o.target, OrderTarget::Group { group_id: g } if g == group_id)
                .then_some(o.plan.as_ref())
                .flatten()
        }
        self.queued
            .iter()
            .rev()
            .find_map(|o| issued(o, group_id))
            .or_else(|| {
                self.in_transit
                    .iter()
                    .rev()
                    .find_map(|t| issued(&t.order, group_id))
            })
            .map(|p| p.steps.as_slice())
            .or_else(|| {
                self.group_orders
                    .iter()
                    .find(|p| p.group_id == group_id && !p.cancelled)
                    .filter(|p| p.active_branch.is_none())
                    .map(|p| p.steps.as_slice())
            })
            .or_else(|| {
                self.pending_standing_plans
                    .iter()
                    .find(|(g, _)| *g == group_id)
                    .map(|(_, p)| p.steps.as_slice())
            })
    }
}

/// Checks one reference from `owner`'s plan to `group_id`'s step `step_index`.
pub(super) fn check_reference(
    owner: u32,
    group_id: u32,
    step_index: u32,
    scenario: &Scenario,
) -> Result<(), String> {
    if group_id == owner {
        return Err("A squad cannot wait on a step of its own plan.".into());
    }
    let Some(target) = scenario.group(group_id) else {
        return Err(format!("Waits on unknown group #{group_id}."));
    };
    if scenario
        .group(owner)
        .is_some_and(|g| is_hostile(g.faction, target.faction))
    {
        return Err(format!("'{}' is not a friendly group.", target.name));
    }
    if step_index as usize >= super::experience::ENGINE_MAX_PLAN_STEPS {
        return Err(format!(
            "'{}' has no step {} in its plan.",
            target.name,
            u64::from(step_index) + 1
        ));
    }
    Ok(())
}

fn references(plan: &OrderPlan) -> impl Iterator<Item = (u32, u32)> + '_ {
    let step_ref = |s: &OrderStep| match s.advance_when {
        StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } => Some((group_id, step_index)),
        _ => None,
    };
    plan.steps
        .iter()
        .filter_map(step_ref)
        .chain(plan.contingencies.iter().flat_map(move |b| {
            let trigger = match b.trigger {
                ContingencyTrigger::GroupStepCompleted {
                    group_id,
                    step_index,
                } => Some((group_id, step_index)),
                _ => None,
            };
            trigger
                .into_iter()
                .chain(b.steps.iter().filter_map(step_ref))
        }))
}

fn group_name(scenario: &Scenario, group_id: u32) -> String {
    scenario
        .group(group_id)
        .map_or_else(|| format!("#{group_id}"), |g| g.name.clone())
}

/// Checks `owner`'s `plan` against the plans the groups it names are following (`plans`): every
/// named step exists, and no main-plan step waits, through other squads, on a later step of
/// `owner`'s own plan (which would leave both waiting forever).
pub(super) fn check_plan_references(
    owner: u32,
    plan: &OrderPlan,
    scenario: &Scenario,
    plans: &PlanLookup<'_>,
) -> Result<(), String> {
    for (group_id, step_index) in references(plan) {
        let len = plans(group_id).map_or(0, <[OrderStep]>::len);
        if step_index as usize >= len {
            let name = group_name(scenario, group_id);
            return Err(if len == 0 {
                format!("'{name}' has no plan to wait on.")
            } else {
                format!(
                    "'{name}' has no step {} in its plan.",
                    u64::from(step_index) + 1
                )
            });
        }
    }
    let steps_of = |g: u32| {
        if g == owner {
            Some(plan.steps.as_slice())
        } else {
            plans(g)
        }
    };
    // Main-plan step (g, i) completes only after (g, i - 1) and after the step it waits on. A
    // loop through `owner` leaves it by such a wait at its lowest step `i` and must come back
    // to some step of `owner` at or after `i`.
    for (i, step) in plan.steps.iter().enumerate() {
        let StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } = step.advance_when
        else {
            continue;
        };
        let mut seen: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut stack = vec![(group_id, step_index)];
        while let Some((g, s)) = stack.pop() {
            if g == owner && s as usize >= i && (s as usize) < plan.steps.len() {
                return Err(format!(
                    "'{}' step {} would wait on this squad's own step {}: the plans would wait \
                     on each other forever.",
                    group_name(scenario, group_id),
                    u64::from(step_index) + 1,
                    i + 1
                ));
            }
            let Some(steps) = steps_of(g) else {
                continue;
            };
            if s as usize >= steps.len() || !seen.insert((g, s)) {
                continue;
            }
            if s > 0 {
                stack.push((g, s - 1));
            }
            if let StepCompletion::OnGroupStepCompleted {
                group_id: h,
                step_index: j,
            } = steps[s as usize].advance_when
            {
                stack.push((h, j));
            }
        }
    }
    Ok(())
}
