//! Validation for live Officer Mode v1/v2 `OrderInput`s, `OrderPlan` queues, Plan B/C
//! contingencies, and scenario `GroupDefinition.standing_plan`s (ADR 0021, ADR 0024).
//!
//! Invariant: all coordinate, duration, percentage, objective-ID, and officer-capacity bounds,
//! and every wait on another squad's step (`coordination_checks.rs`), are validated before enqueueing
//! or starting a battle; invalid inputs are rejected cleanly.

use super::{
    coordination_checks::{self, PlanLookup},
    experience::{
        profile, CONTINGENCY_LABEL_MAX, ENGINE_MAX_CONTINGENCIES, ENGINE_MAX_CONTINGENCY_STEPS,
        ENGINE_MAX_PLAN_STEPS,
    },
};
use crate::types::*;

fn validate_point(map: &ArenaMap, p: Point, label: &str) -> Result<(), String> {
    if !p.x.is_finite() || !p.y.is_finite() {
        return Err(format!("{label} coordinates must be finite."));
    }
    if p.x < 0.0 || p.y < 0.0 || p.x > map.width as f64 || p.y > map.height as f64 {
        return Err(format!("{label} must lie inside the map."));
    }
    Ok(())
}

/// Validates a live `OrderInput` (single v1 payload or v2 `OrderPlan`) against the scenario and
/// active commander's `OfficerExperience` capacity limits. `plans` gives the plan each other
/// group will be following, for steps that wait on it.
pub(crate) fn validate_order_input(
    input: &OrderInput,
    scenario: &Scenario,
    player_faction: u32,
    exp: OfficerExperience,
    plans: &PlanLookup<'_>,
) -> Result<(), String> {
    let cap = profile(exp);
    match input.target {
        OrderTarget::CommanderSelf => {
            if input.plan.is_some() {
                return Err("Stacked order plans apply to squad groups, not CommanderSelf.".into());
            }
            match input.payload {
                OrderPayload::CommanderMove { destination, .. } => {
                    validate_point(&scenario.map, destination, "Commander destination")?;
                }
                OrderPayload::CommanderFollow {
                    group_id,
                    distance_m,
                } => {
                    if !distance_m.is_finite() || distance_m <= 0.0 {
                        return Err("Follow distance must be a positive finite number.".into());
                    }
                    let ok = scenario
                        .group(group_id)
                        .is_some_and(|g| g.faction == player_faction);
                    if !ok {
                        return Err("CommanderFollow must target a friendly group.".into());
                    }
                }
                OrderPayload::Hold { position } => {
                    if let Some(p) = position {
                        validate_point(&scenario.map, p, "Hold position")?;
                    }
                }
                OrderPayload::CancelOrder => {}
                _ => {
                    return Err(
                        "CommanderSelf only accepts self-movement, Hold, or CancelOrder.".into(),
                    );
                }
            }
        }
        OrderTarget::Group { group_id } => {
            let ok = scenario
                .group(group_id)
                .is_some_and(|g| g.faction == player_faction);
            if !ok {
                return Err("Group order must target a friendly group.".into());
            }
            if let Some(plan) = &input.plan {
                validate_order_plan(
                    plan,
                    group_id,
                    scenario,
                    (cap.max_queue_steps as usize, cap.max_contingencies as usize),
                    plans,
                )?;
            } else {
                validate_squad_payload(&input.payload, &scenario.map)?;
            }
        }
        OrderTarget::NearbyVoice { radius_m } => {
            if !radius_m.is_finite() || radius_m <= 0.0 {
                return Err("NearbyVoice radius must be a positive finite number.".into());
            }
            if input.plan.is_some() {
                return Err("Stacked order plans require an OrderTarget::Group recipient.".into());
            }
            validate_squad_payload(&input.payload, &scenario.map)?;
        }
    }
    Ok(())
}

/// Validates a single squad-level `OrderPayload`.
pub(crate) fn validate_squad_payload(payload: &OrderPayload, map: &ArenaMap) -> Result<(), String> {
    match *payload {
        OrderPayload::RequestFire { .. } => {
            Err("Only the commander can request battery fire.".into())
        }
        OrderPayload::CommanderMove { .. } | OrderPayload::CommanderFollow { .. } => {
            Err("Self-movement payloads require OrderTarget::CommanderSelf.".into())
        }
        OrderPayload::MoveAdvance { destination, .. } => {
            validate_point(map, destination, "Move destination")
        }
        OrderPayload::Hold { position } => {
            if let Some(p) = position {
                validate_point(map, p, "Hold position")?;
            }
            Ok(())
        }
        OrderPayload::AssaultCharge { target_point } => {
            validate_point(map, target_point, "Assault target")
        }
        OrderPayload::FallBackRally { destination } => {
            validate_point(map, destination, "Rally destination")
        }
        OrderPayload::FireOnBeatenZone { center, radius } => {
            validate_point(map, center, "Beaten-zone centre")?;
            if !radius.is_finite() || radius <= 0.0 {
                return Err("Beaten-zone radius must be positive and finite.".into());
            }
            Ok(())
        }
        OrderPayload::OrientEmplaced { target_point, .. } => {
            validate_point(map, target_point, "Emplaced weapon target")
        }
        OrderPayload::RelocateEmplaced {
            destination,
            facing_rad,
            ..
        } => {
            validate_point(map, destination, "Emplaced weapon destination")?;
            if !facing_rad.is_finite() {
                return Err("Emplaced weapon facing must be finite.".into());
            }
            Ok(())
        }
        OrderPayload::SetFormation { .. }
        | OrderPayload::SetFireDiscipline { .. }
        | OrderPayload::CancelOrder => Ok(()),
    }
}

fn validate_step(step: &OrderStep, owner: u32, scenario: &Scenario) -> Result<(), String> {
    validate_squad_payload(&step.payload, &scenario.map)?;
    match step.advance_when {
        StepCompletion::Immediate | StepCompletion::OnFormationReady => Ok(()),
        StepCompletion::OnArrival { radius_m } => {
            if !radius_m.is_finite() || radius_m <= 0.0 {
                return Err("OnArrival radius must be a positive finite number.".into());
            }
            Ok(())
        }
        StepCompletion::AfterSeconds { seconds } => {
            if !seconds.is_finite() || seconds < 0.0 {
                return Err("AfterSeconds duration must be a non-negative finite number.".into());
            }
            Ok(())
        }
        StepCompletion::OnObjectiveCaptured { objective_id } => {
            if !scenario
                .objective_zones
                .iter()
                .any(|z| z.id == objective_id)
            {
                return Err(format!(
                    "Step completion references unknown objective #{objective_id}."
                ));
            }
            Ok(())
        }
        StepCompletion::OnGroupStepCompleted {
            group_id,
            step_index,
        } => coordination_checks::check_reference(owner, group_id, step_index, scenario),
    }
}

fn validate_trigger(
    trigger: &ContingencyTrigger,
    owner: u32,
    scenario: &Scenario,
) -> Result<(), String> {
    match *trigger {
        ContingencyTrigger::PinnedForSeconds { seconds }
        | ContingencyTrigger::OfficerContactLostSeconds { seconds } => {
            if !seconds.is_finite() || seconds <= 0.0 {
                return Err("Contingency trigger seconds must be positive and finite.".into());
            }
            Ok(())
        }
        ContingencyTrigger::CasualtiesExceedPercent { percent }
        | ContingencyTrigger::AmmoBelowPercent { percent } => {
            if !percent.is_finite() || !(0.0..=100.0).contains(&percent) {
                return Err("Contingency trigger percent must be between 0 and 100.".into());
            }
            Ok(())
        }
        ContingencyTrigger::ObjectiveCaptured { objective_id } => {
            if !scenario
                .objective_zones
                .iter()
                .any(|z| z.id == objective_id)
            {
                return Err(format!(
                    "Contingency trigger references unknown objective #{objective_id}."
                ));
            }
            Ok(())
        }
        ContingencyTrigger::HeavyMgJammedOrLost => Ok(()),
        ContingencyTrigger::GroupStepCompleted {
            group_id,
            step_index,
        } => coordination_checks::check_reference(owner, group_id, step_index, scenario),
    }
}

/// Validates group `owner`'s `OrderPlan` against the `(steps, contingencies)` limits and, for
/// steps that wait on another squad, the plans those squads follow (`plans`).
pub(crate) fn validate_order_plan(
    plan: &OrderPlan,
    owner: u32,
    scenario: &Scenario,
    (max_steps, max_contingencies): (usize, usize),
    plans: &PlanLookup<'_>,
) -> Result<(), String> {
    // The messages are player-facing: Officer Mode shows them while a plan is drafted.
    if plan.steps.is_empty() {
        return Err("Add at least one step.".into());
    }
    let max_steps = max_steps.min(ENGINE_MAX_PLAN_STEPS);
    if plan.steps.len() > max_steps {
        return Err(format!(
            "This commander can queue at most {max_steps} step(s); the plan has {}.",
            plan.steps.len()
        ));
    }
    for step in &plan.steps {
        validate_step(step, owner, scenario)?;
    }
    let max_contingencies = max_contingencies.min(ENGINE_MAX_CONTINGENCIES);
    if plan.contingencies.len() > max_contingencies {
        return Err(format!(
            "This commander can prepare at most {max_contingencies} contingency plan(s); the plan has {}.",
            plan.contingencies.len()
        ));
    }
    for branch in &plan.contingencies {
        if branch.label.trim().is_empty() || branch.label.len() > CONTINGENCY_LABEL_MAX {
            return Err(format!(
                "Contingency labels need 1–{CONTINGENCY_LABEL_MAX} characters."
            ));
        }
        validate_trigger(&branch.trigger, owner, scenario)?;
        if branch.steps.is_empty() || branch.steps.len() > ENGINE_MAX_CONTINGENCY_STEPS {
            return Err(format!(
                "{} needs 1–{ENGINE_MAX_CONTINGENCY_STEPS} steps.",
                branch.label.trim()
            ));
        }
        for step in &branch.steps {
            validate_step(step, owner, scenario)?;
        }
    }
    coordination_checks::check_plan_references(owner, plan, scenario, plans)
}

/// Validates all `GroupDefinition.standing_plan` entries during `validate_scenario`.
pub(crate) fn validate_standing_plans(
    s: &Scenario,
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    let standing = |g: u32| {
        s.group(g)
            .and_then(|d| d.standing_plan.as_ref())
            .map(|p| p.steps.as_slice())
    };
    for group in &s.groups {
        if let Some(plan) = &group.standing_plan {
            if let Err(msg) = validate_order_plan(
                plan,
                group.id,
                s,
                (ENGINE_MAX_PLAN_STEPS, ENGINE_MAX_CONTINGENCIES),
                &standing,
            ) {
                add(
                    IssueCode::InvalidStandingPlan,
                    format!("Group '{}' standing plan: {msg}", group.name),
                    group.leader,
                );
            }
        }
    }
}
