//! Stacked multi-step order queue runtime for groups (ADR 0024 §2–§3).
//!
//! Shared identically between live Officer Mode orders and Vanilla Doctrine pre-battle
//! `GroupDefinition.standing_plan` queues. Evaluates `StepCompletion` conditions strictly from
//! local/perceived squad state (zero unseen-enemy leaks) and applies each step's `OrderPayload`.
//! Counts completed main-plan steps, including the final one, for squads waiting on them
//! (`coordination.rs`, ADR 0024 §2a); completing the final step never advances the plan.

use crate::{
    definitions::STEP,
    formations::FormationSystem,
    mounts::{MountSystem, Receivers},
    objectives::ObjectiveSystem,
    terrain::Terrain,
    types::*,
    unit::Unit,
};
use std::collections::BTreeSet;

/// Active maneuver, beaten-zone, stacked step queue, and Plan B/C contingency state for one group.
#[derive(Clone, Debug)]
pub(crate) struct GroupPlanRuntime {
    pub group_id: u32,
    pub maneuver: Option<OrderPayload>,
    pub beaten_zone: Option<(Point, f64)>,
    pub delivered_tick: u32,
    pub steps: Vec<OrderStep>,
    pub step_index: usize,
    pub step_started_tick: u32,
    pub contingencies: Vec<ContingencyBranch>,
    pub active_branch: Option<String>,
    pub contingency_fired: bool,
    pub initial_member_count: usize,
    pub initial_ammo_total: u32,
    pub initial_member_ammo: Vec<(u32, u32)>,
    pub pinned_streak_ticks: u32,
    pub last_officer_contact_tick: u32,
    pub cancelled: bool,
    /// Main-plan steps completed so far; counts only while no Plan B/C branch is active.
    pub main_steps_completed: usize,
    /// Each completed main-plan step as reported (`None`: its group had no leader to report it).
    pub completed_steps: Vec<Option<super::coordination::CompletedStep>>,
    /// Reports received of other groups' completed steps: `(group, step, deliver tick)`.
    pub step_reports: Vec<(u32, u32, u32)>,
}

impl GroupPlanRuntime {
    pub(crate) fn new(
        group_id: u32,
        scenario: &Scenario,
        units: &[Unit],
        delivered_tick: u32,
    ) -> Self {
        let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
        let mut initial_member_ammo = Vec::new();
        let mut initial_ammo_total = 0u32;
        let mut initial_member_count = 0usize;
        for u in units {
            if u.placement.group.is_some_and(|gid| subtree.contains(&gid))
                && u.is_combat_effective()
            {
                initial_member_count += 1;
                let rounds = crate::magazine::rounds_available(u);
                initial_ammo_total = initial_ammo_total.saturating_add(rounds);
                initial_member_ammo.push((u.placement.id, rounds));
            }
        }
        Self {
            group_id,
            maneuver: None,
            beaten_zone: None,
            delivered_tick,
            steps: Vec::new(),
            step_index: 0,
            step_started_tick: delivered_tick,
            contingencies: Vec::new(),
            active_branch: None,
            contingency_fired: false,
            initial_member_count,
            initial_ammo_total,
            initial_member_ammo,
            pinned_streak_ticks: 0,
            last_officer_contact_tick: delivered_tick,
            cancelled: false,
            main_steps_completed: 0,
            completed_steps: Vec::new(),
            step_reports: Vec::new(),
        }
    }

    pub(crate) fn to_snapshot(&self, tick: u32) -> ActiveGroupOrderSnapshot {
        let remaining_steps = if self.step_index < self.steps.len() {
            self.steps[self.step_index..].to_vec()
        } else {
            Vec::new()
        };
        ActiveGroupOrderSnapshot {
            group_id: self.group_id,
            known_tick: tick,
            maneuver: self.maneuver,
            beaten_zone: self.beaten_zone.map(|(p, _)| p),
            beaten_zone_radius: self.beaten_zone.map(|(_, r)| r),
            delivered_tick: self.delivered_tick,
            active_step_index: self.step_index as u32,
            total_steps: self.steps.len() as u32,
            active_branch: self.active_branch.clone(),
            remaining_steps,
        }
    }
}

/// The soldiers and the formation and gun systems an order acts on at `tick` as it is delivered,
/// installed, or advanced, borrowed together so the order paths take one argument. Per-unit order
/// overrides stay with `OrderSystem` and travel beside it.
pub(crate) struct OrderSubjects<'a> {
    pub units: &'a mut [Unit],
    pub formations: &'a mut FormationSystem,
    pub mounts: &'a mut MountSystem,
    pub tick: u32,
}

/// Applies one squad `OrderPayload` to all combat-effective members in `subtree` and updates
/// `plan`'s active maneuver / beaten-zone state.
pub(crate) fn apply_payload_to_group(
    plan: &mut GroupPlanRuntime,
    subtree: &BTreeSet<u32>,
    group_faction: u32,
    payload: OrderPayload,
    unit_overrides: &mut [Option<super::UnitOrderOverride>],
    subj: &mut OrderSubjects<'_>,
) {
    let tick = subj.tick;
    for &gid in subtree {
        subj.mounts
            .apply_order(Receivers::Squad(gid), subj.units, group_faction, payload);
    }
    let member_indices: Vec<usize> = subj
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| {
            u.placement.group.is_some_and(|gid| subtree.contains(&gid)) && u.is_combat_effective()
        })
        .map(|(idx, _)| idx)
        .collect();
    if member_indices.is_empty() {
        return;
    }
    match payload {
        OrderPayload::SetFormation { formation } => {
            for &gid in subtree {
                subj.formations
                    .set_group_formation(gid, formation, subj.units, tick);
            }
        }
        OrderPayload::SetFireDiscipline { discipline } => {
            for &gid in subtree {
                subj.formations
                    .set_group_fire_discipline(gid, discipline, subj.units);
            }
        }
        OrderPayload::FireOnBeatenZone { center, radius } => {
            for &idx in &member_indices {
                subj.units[idx].combat.beaten_zone_order = Some((center, radius));
            }
            plan.beaten_zone = Some((center, radius));
        }
        OrderPayload::CancelOrder => {
            end_zone_fire(subj.units, subtree);
            for &idx in &member_indices {
                subj.units[idx].needs_decision = true;
                if let Some(slot) = unit_overrides.get_mut(idx) {
                    *slot = None;
                }
            }
            plan.maneuver = None;
            plan.beaten_zone = None;
            plan.steps.clear();
            plan.contingencies.clear();
            plan.cancelled = true;
        }
        OrderPayload::MoveAdvance { .. }
        | OrderPayload::Hold { .. }
        | OrderPayload::AssaultCharge { .. }
        | OrderPayload::FallBackRally { .. } => {
            // A new manoeuvre ends the fire on a zone (ADR 0019 amendment); a zone ordered after it
            // stands beside it.
            plan.maneuver = Some(payload);
            plan.beaten_zone = None;
            plan.delivered_tick = tick;
            end_zone_fire(subj.units, subtree);
            for &idx in &member_indices {
                if let Some(slot) = unit_overrides.get_mut(idx) {
                    *slot = None;
                }
                subj.units[idx].needs_decision = true;
            }
        }
        OrderPayload::OrientEmplaced { .. } | OrderPayload::RelocateEmplaced { .. } => {
            for &idx in &member_indices {
                subj.units[idx].needs_decision = true;
            }
        }
        OrderPayload::RequestFire { .. }
        | OrderPayload::CommanderMove { .. }
        | OrderPayload::CommanderFollow { .. } => {}
    }
}

/// Ends an ordered fire on a zone for every soldier of `subtree`, broken ones too: a man who rallies
/// does not go back to a zone the squad has left.
fn end_zone_fire(units: &mut [Unit], subtree: &BTreeSet<u32>) {
    for u in units {
        if u.placement.group.is_some_and(|g| subtree.contains(&g)) {
            u.combat.beaten_zone_order = None;
        }
    }
}

/// Replaces `plan`'s active step sequence and immediately activates step 0 (chained through any
/// leading `Immediate` steps).
pub(crate) fn install_steps(
    plan: &mut GroupPlanRuntime,
    steps: Vec<OrderStep>,
    scenario: &Scenario,
    subtree: &BTreeSet<u32>,
    unit_overrides: &mut [Option<super::UnitOrderOverride>],
    subj: &mut OrderSubjects<'_>,
) {
    let tick = subj.tick;
    let Some(group_faction) = scenario.group(plan.group_id).map(|g| g.faction) else {
        return;
    };
    plan.steps = steps;
    plan.step_index = 0;
    plan.step_started_tick = tick;
    plan.delivered_tick = tick;
    plan.cancelled = false;
    activate_current_step(plan, subtree, group_faction, unit_overrides, subj);
}

fn activate_current_step(
    plan: &mut GroupPlanRuntime,
    subtree: &BTreeSet<u32>,
    group_faction: u32,
    unit_overrides: &mut [Option<super::UnitOrderOverride>],
    subj: &mut OrderSubjects<'_>,
) {
    // Chain through consecutive `Immediate` steps when more steps follow.
    for _ in 0..super::experience::ENGINE_MAX_PLAN_STEPS {
        let Some(step) = plan.steps.get(plan.step_index).copied() else {
            return;
        };
        plan.step_started_tick = subj.tick;
        apply_payload_to_group(
            plan,
            subtree,
            group_faction,
            step.payload,
            unit_overrides,
            subj,
        );
        if plan.cancelled {
            return;
        }
        let immediate = matches!(step.advance_when, StepCompletion::Immediate);
        if immediate {
            plan.mark_step_completed(plan.step_index);
        }
        if immediate && plan.step_index + 1 < plan.steps.len() {
            plan.step_index += 1;
        } else {
            break;
        }
    }
}

/// Checks whether `plan`'s active `OrderStep` has completed and advances to the next step if any.
/// The final main-plan step is checked too, only to record its completion.
pub(crate) fn step_progression(
    plan: &mut GroupPlanRuntime,
    scenario: &Scenario,
    subtree: &BTreeSet<u32>,
    unit_overrides: &mut [Option<super::UnitOrderOverride>],
    subj: &mut OrderSubjects<'_>,
    terrain: Terrain<'_>,
    objectives: &ObjectiveSystem,
) {
    if plan.cancelled {
        return;
    }
    let Some(step) = plan.steps.get(plan.step_index).copied() else {
        return;
    };
    let last = plan.step_index + 1 >= plan.steps.len();
    if last && (plan.active_branch.is_some() || plan.main_steps_completed > plan.step_index) {
        return;
    }
    let Some(group_faction) = scenario.group(plan.group_id).map(|g| g.faction) else {
        return;
    };
    if step_done(
        plan,
        step,
        group_faction,
        scenario,
        subj,
        terrain,
        objectives,
    ) {
        plan.mark_step_completed(plan.step_index);
        if !last {
            plan.step_index += 1;
            activate_current_step(plan, subtree, group_faction, unit_overrides, subj);
        }
    }
}

fn step_done(
    plan: &GroupPlanRuntime,
    step: OrderStep,
    group_faction: u32,
    scenario: &Scenario,
    subj: &OrderSubjects<'_>,
    terrain: Terrain<'_>,
    objectives: &ObjectiveSystem,
) -> bool {
    let tick = subj.tick;
    match step.advance_when {
        StepCompletion::Immediate => true,
        StepCompletion::OnArrival { radius_m } => {
            let target = match step.payload {
                OrderPayload::MoveAdvance { destination, .. }
                | OrderPayload::FallBackRally { destination }
                | OrderPayload::RelocateEmplaced { destination, .. } => {
                    Some(crate::formations::project_clear(terrain, destination))
                }
                OrderPayload::Hold { position } => {
                    position.map(|p| crate::formations::project_clear(terrain, p))
                }
                OrderPayload::AssaultCharge { target_point } => {
                    Some(crate::formations::project_clear(terrain, target_point))
                }
                _ => None,
            };
            target.is_some_and(|dest| {
                super::hierarchy::combat_effective_group_leader(scenario, subj.units, plan.group_id)
                    .and_then(|id| {
                        subj.units
                            .binary_search_by_key(&id, |u| u.placement.id)
                            .ok()
                    })
                    .is_some_and(|lidx| {
                        subj.units[lidx].nav.position.distance(dest) <= radius_m + 1e-9
                    })
            })
        }
        StepCompletion::OnFormationReady => {
            tick > plan.step_started_tick && !subj.formations.is_reorganizing(plan.group_id, tick)
        }
        StepCompletion::AfterSeconds { seconds } => {
            tick.saturating_sub(plan.step_started_tick) as f64 * STEP >= seconds - 1e-9
        }
        StepCompletion::OnObjectiveCaptured { objective_id } => objectives
            .group_known_owners(plan.group_id)
            .into_iter()
            .any(|(zid, owner)| zid == objective_id && owner == Some(group_faction)),
        StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } => plan.has_heard(group_id, step_index, tick),
    }
}
