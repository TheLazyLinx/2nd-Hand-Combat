//! Strictly perceived/local Plan B and Plan C contingency trigger evaluation (ADR 0024 §3).
//!
//! Invariant: ZERO unseen-enemy leaks. Every trigger reads only local squad member morale/wounds,
//! local squad ammo, squad-observed objective owners (`ObjectiveSystem::group_known_owners`),
//! squad voice-contact timestamps, assigned emplaced weapon state, or delivered reports of a
//! friendly group's completed plan step (`coordination.rs`).

use super::queue::GroupPlanRuntime;
use crate::{
    definitions::STEP, morale::noise, mounts::MountSystem, objectives::ObjectiveSystem, types::*,
    unit::Unit,
};
use std::collections::BTreeSet;

/// Updates per-group continuous contingency counters (pinned streak & last officer contact tick)
/// once per simulation tick before checking Plan B / Plan C triggers.
pub(crate) fn update_group_trackers(
    plan: &mut GroupPlanRuntime,
    scenario: &Scenario,
    units: &[Unit],
    subtree: &BTreeSet<u32>,
    active_commander_idx: Option<usize>,
    officer_mode: bool,
    tick: u32,
) {
    let mut present_total = 0usize;
    let mut pinned_or_broken = 0usize;
    for u in units {
        if u.placement.group.is_some_and(|gid| subtree.contains(&gid)) && u.is_present() {
            present_total += 1;
            if matches!(
                u.morale.as_ref().map(|m| m.kind()),
                Some(MoraleStateKind::Pinned | MoraleStateKind::Broken)
            ) {
                pinned_or_broken += 1;
            }
        }
    }
    if present_total > 0 && pinned_or_broken * 2 >= present_total {
        plan.pinned_streak_ticks = plan.pinned_streak_ticks.saturating_add(1);
    } else {
        plan.pinned_streak_ticks = 0;
    }

    // Refresh `last_officer_contact_tick` strictly from local voice aura:
    // - Officer Mode: squad acting leader within attenuated voice range of active commander.
    // - Vanilla Skirmish: squad acting leader within voice range of parent group acting leader,
    //   or designated leader still combat-effective when root group.
    let leader_idx =
        super::hierarchy::combat_effective_group_leader(scenario, units, plan.group_id)
            .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok());
    if officer_mode {
        if let (Some(lidx), Some(cidx)) = (leader_idx, active_commander_idx) {
            let cmd = &units[cidx];
            let leader = &units[lidx];
            if cmd.is_combat_effective()
                && (lidx == cidx
                    || leader.nav.position.distance(cmd.nav.position)
                        <= noise::effective_voice_range(leader, cmd) + 1e-9)
            {
                plan.last_officer_contact_tick = tick;
            }
        }
    } else if let Some(lidx) = leader_idx {
        let group = scenario.group(plan.group_id);
        let parent_id = group.and_then(|g| g.parent);
        let in_contact = if let Some(pid) = parent_id {
            super::hierarchy::combat_effective_group_leader(scenario, units, pid)
                .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
                .is_some_and(|pidx| {
                    let parent = &units[pidx];
                    let leader = &units[lidx];
                    pidx == lidx
                        || leader.nav.position.distance(parent.nav.position)
                            <= noise::effective_voice_range(leader, parent) + 1e-9
                })
        } else {
            // Root group in Vanilla Skirmish: contact holds while designated leader stays effective.
            group
                .and_then(|g| g.leader)
                .is_none_or(|desig| units[lidx].placement.id == desig)
        };
        if in_contact {
            plan.last_officer_contact_tick = tick;
        }
    }
}

/// Evaluates `plan.contingencies` in priority order (Plan B, then Plan C). Returns the index of
/// the first triggered branch if none has fired yet; strictly one-shot per active plan.
pub(crate) fn evaluate_trigger(
    plan: &GroupPlanRuntime,
    scenario: &Scenario,
    units: &[Unit],
    subtree: &BTreeSet<u32>,
    objectives: &ObjectiveSystem,
    mounts: &MountSystem,
    tick: u32,
) -> Option<usize> {
    if plan.contingency_fired || plan.contingencies.is_empty() {
        return None;
    }
    let group_faction = scenario.group(plan.group_id)?.faction;
    for (idx, branch) in plan.contingencies.iter().enumerate() {
        let matched = match branch.trigger {
            ContingencyTrigger::PinnedForSeconds { seconds } => {
                plan.pinned_streak_ticks as f64 * STEP >= seconds - 1e-9
            }
            ContingencyTrigger::CasualtiesExceedPercent { percent } => {
                if plan.initial_member_count == 0 {
                    false
                } else {
                    let effective = units
                        .iter()
                        .filter(|u| {
                            u.placement.group.is_some_and(|gid| subtree.contains(&gid))
                                && u.is_combat_effective()
                        })
                        .count();
                    let lost = plan.initial_member_count.saturating_sub(effective);
                    let pct = (lost as f64 / plan.initial_member_count as f64) * 100.0;
                    pct >= percent - 1e-9
                }
            }
            ContingencyTrigger::ObjectiveCaptured { objective_id } => objectives
                .group_known_owners(plan.group_id)
                .into_iter()
                .any(|(zid, owner)| zid == objective_id && owner == Some(group_faction)),
            ContingencyTrigger::OfficerContactLostSeconds { seconds } => {
                let elapsed = tick.saturating_sub(plan.last_officer_contact_tick) as f64 * STEP;
                elapsed >= seconds - 1e-9
            }
            ContingencyTrigger::AmmoBelowPercent { percent } => {
                if plan.initial_ammo_total == 0 {
                    false
                } else {
                    let mut living = 0usize;
                    let mut frac_sum = 0.0_f64;
                    for &(uid, start_rounds) in &plan.initial_member_ammo {
                        if start_rounds == 0 {
                            continue;
                        }
                        if let Ok(uidx) = units.binary_search_by_key(&uid, |u| u.placement.id) {
                            let u = &units[uidx];
                            if u.is_combat_effective() {
                                living += 1;
                                let rem = crate::magazine::rounds_available(u) as f64;
                                frac_sum += (rem / start_rounds as f64).min(1.0);
                            }
                        }
                    }
                    living > 0 && (frac_sum / living as f64) * 100.0 <= percent + 1e-9
                }
            }
            ContingencyTrigger::HeavyMgJammedOrLost => {
                mounts.group_mg_jammed_or_lost(group_faction, subtree, units)
            }
            ContingencyTrigger::GroupStepCompleted {
                group_id,
                step_index,
            } => plan.has_heard(group_id, step_index, tick),
        };
        if matched {
            return Some(idx);
        }
    }
    None
}
