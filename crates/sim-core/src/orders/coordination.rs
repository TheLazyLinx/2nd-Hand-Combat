//! "Another squad has reached its position" (ADR 0024 §2a): plan steps and Plan B/C triggers that
//! wait on a named friendly group completing a named step of the plan it is following.
//!
//! Invariants:
//! - A completion is a fact about the reporting group's own plan, never about enemies.
//! - Word is never known at once. Each completed main-plan step is recorded once, with the tick
//!   and the reporting acting leader's position, voice and noise. Word of it reaches any squad
//!   waiting on it at that tick plus the commander-report delay from there to the waiting squad's
//!   acting leader (`report_delay_seconds` within voice range, otherwise a runner). The runner
//!   passes the word on, so a squad that starts waiting later still hears: at once if that time
//!   has passed. A step completed while its group had no combat-effective leader is never told.
//! - Only main-plan steps count. Steps of an active Plan B/C branch complete nothing others can
//!   wait on, so a destroyed or diverted squad's condition never fires. A group's new main plan
//!   supersedes its old completions: waiting squads then wait on the new plan's steps.
//! - Zero allocation on ticks with nothing to report; no RNG.

use super::{hierarchy, queue::GroupPlanRuntime, transport, OrderSystem};
use crate::{morale::noise, types::*, unit::Unit};

/// Most reports a group keeps: a plan names at most 4 steps and 2 branches of 1–2 steps.
const MAX_STEP_REPORTS: usize = 8;

/// One completed main-plan step, as its group's acting leader reported it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CompletedStep {
    tick: u32,
    sender_id: u32,
    position: Point,
    voice_range: f64,
    noise: f64,
    report_delay_seconds: f64,
}

impl CompletedStep {
    fn new(sender: &Unit, tick: u32) -> Self {
        Self {
            tick,
            sender_id: sender.placement.id,
            position: sender.nav.position,
            voice_range: sender.def.voice_range,
            noise: sender.local_noise,
            report_delay_seconds: sender.def.report_delay_seconds,
        }
    }

    /// The tick word of this step reaches `receiver`: the commander-report delay (voice range,
    /// otherwise a runner) from where the sender stood, counted from the completion.
    fn deliver_tick(&self, receiver: &Unit) -> u32 {
        if receiver.placement.id == self.sender_id {
            return self.tick;
        }
        let voice_range = noise::attenuated_voice_range(
            self.voice_range.min(receiver.def.voice_range),
            self.noise.max(receiver.local_noise),
        );
        let distance = self.position.distance(receiver.nav.position);
        let delay = transport::report_delay_ticks(
            distance,
            distance <= voice_range + 1e-9,
            self.report_delay_seconds,
        );
        self.tick.saturating_add(delay)
    }
}

impl GroupPlanRuntime {
    /// Starts counting a newly installed main plan: completions and received reports reset.
    pub(crate) fn start_main_plan(&mut self) {
        self.main_steps_completed = 0;
        self.completed_steps.clear();
        self.step_reports.clear();
    }

    /// Records that main-plan step `index` completed (nothing while a branch is active).
    pub(crate) fn mark_step_completed(&mut self, index: usize) {
        if self.active_branch.is_none() {
            self.main_steps_completed = self.main_steps_completed.max(index + 1);
        }
    }

    /// Calls `f(group, step)` for each step of another group this plan's steps, or its unfired
    /// branches, wait on.
    fn for_each_wait(&self, mut f: impl FnMut(u32, u32)) {
        for (group, step) in self.steps.iter().filter_map(step_wait) {
            f(group, step);
        }
        if self.contingency_fired {
            return;
        }
        for branch in &self.contingencies {
            let trigger = match branch.trigger {
                ContingencyTrigger::GroupStepCompleted {
                    group_id,
                    step_index,
                } => Some((group_id, step_index)),
                _ => None,
            };
            for (group, step) in trigger
                .into_iter()
                .chain(branch.steps.iter().filter_map(step_wait))
            {
                f(group, step);
            }
        }
    }

    fn has_report(&self, group: u32, step: u32) -> bool {
        self.step_reports
            .iter()
            .any(|&(g, s, _)| g == group && s == step)
    }

    /// True once word that `group` completed step `step` has reached this group by `tick`.
    pub(crate) fn has_heard(&self, group: u32, step: u32, tick: u32) -> bool {
        self.step_reports
            .iter()
            .any(|&(g, s, deliver)| g == group && s == step && deliver <= tick)
    }
}

fn step_wait(s: &OrderStep) -> Option<(u32, u32)> {
    match s.advance_when {
        StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } => Some((group_id, step_index)),
        _ => None,
    }
}

fn leader<'u>(scenario: &Scenario, units: &'u [Unit], group_id: u32) -> Option<&'u Unit> {
    hierarchy::combat_effective_group_leader(scenario, units, group_id)
        .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
        .map(|i| &units[i])
}

impl OrderSystem {
    /// Records the main-plan steps completed this tick, then gives every waiting squad the
    /// arrival tick of each completion it waits on and has no word of yet. Runs once per tick
    /// after the group plans have stepped.
    pub(super) fn pass_on_step_completions(
        &mut self,
        scenario: &Scenario,
        units: &[Unit],
        tick: u32,
    ) {
        for plan in &mut self.group_orders {
            while plan.completed_steps.len() < plan.main_steps_completed {
                let record = leader(scenario, units, plan.group_id)
                    .map(|sender| CompletedStep::new(sender, tick));
                plan.completed_steps.push(record);
            }
        }
        for j in 0..self.group_orders.len() {
            let waiting = &self.group_orders[j];
            if waiting.cancelled {
                continue;
            }
            let mut receiver: Option<Option<&Unit>> = None;
            let mut found: Vec<StepReport> = Vec::new();
            waiting.for_each_wait(|from, step| {
                if waiting.has_report(from, step)
                    || waiting.step_reports.len() + found.len() >= MAX_STEP_REPORTS
                    || found
                        .iter()
                        .any(|r| r.from_group_id == from && r.step_index == step)
                {
                    return;
                }
                let Some(done) = self
                    .group_orders
                    .iter()
                    .find(|p| p.group_id == from && p.group_id != waiting.group_id)
                    .and_then(|p| p.completed_steps.get(step as usize).copied().flatten())
                else {
                    return;
                };
                let Some(to) =
                    *receiver.get_or_insert_with(|| leader(scenario, units, waiting.group_id))
                else {
                    return;
                };
                found.push(StepReport {
                    completed_tick: done.tick,
                    from_group_id: from,
                    step_index: step,
                    to_group_id: waiting.group_id,
                    deliver_tick: done.deliver_tick(to),
                });
            });
            for report in found {
                self.group_orders[j].step_reports.push((
                    report.from_group_id,
                    report.step_index,
                    report.deliver_tick,
                ));
                self.events.push_step_report(report);
            }
        }
    }
}
