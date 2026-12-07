//! Validation of plans that wait on another squad's step (ADR 0024 §2a): self-reference, unknown
//! or hostile groups, steps the named plan lacks, and waiting loops are refused, for standing
//! plans (`validate_scenario`) and live Officer Mode orders (`Battle::check_order`).

use super::coordination_tests::{advance, after_bound, group, p, scenario, soldier, step};
use crate::{battle::Battle, types::*, validation::validate_scenario};

const BOUND: u32 = 20;
const BASE: u32 = 10;

fn waits_on(group_id: u32, step_index: u32) -> StepCompletion {
    StepCompletion::OnGroupStepCompleted {
        group_id,
        step_index,
    }
}

fn plan(steps: Vec<OrderStep>) -> OrderPlan {
    OrderPlan {
        steps,
        contingencies: vec![],
    }
}

fn hold_until(c: StepCompletion) -> OrderStep {
    step(OrderPayload::Hold { position: None }, c)
}

/// Base and bound groups with the given standing plans; returns the standing-plan issues.
fn standing_issues(base: Option<OrderPlan>, bound: Option<OrderPlan>) -> Vec<String> {
    let mut g_base = group(BASE, "Base", 0, 11);
    g_base.standing_plan = base;
    let mut g_bound = group(BOUND, "Bound", 0, 21);
    g_bound.standing_plan = bound;
    let mut groups = vec![g_base, g_bound];
    groups.push(group(30, "Feind", 1, 99));
    let mut sc = scenario(groups, vec![]);
    sc.units.iter_mut().find(|u| u.id == 99).unwrap().group = Some(30);
    validate_scenario(&sc, true)
        .issues
        .into_iter()
        .filter(|i| i.code == IssueCode::InvalidStandingPlan)
        .map(|i| i.message)
        .collect()
}

fn one_step_bound() -> Option<OrderPlan> {
    Some(plan(vec![advance(40.5, 10.5)]))
}

#[test]
fn a_well_formed_wait_on_another_squad_validates() {
    let base = plan(vec![hold_until(after_bound(0)), advance(60.5, 50.5)]);
    assert!(standing_issues(Some(base), one_step_bound()).is_empty());
}

#[test]
fn a_squad_cannot_wait_on_its_own_plan() {
    let base = plan(vec![
        hold_until(StepCompletion::Immediate),
        hold_until(waits_on(BASE, 0)),
    ]);
    let issues = standing_issues(Some(base), None);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].contains("its own plan"), "{issues:?}");
}

#[test]
fn unknown_and_hostile_groups_are_refused() {
    let unknown = standing_issues(Some(plan(vec![hold_until(waits_on(77, 0))])), None);
    assert!(unknown[0].contains("unknown group #77"), "{unknown:?}");
    let hostile = standing_issues(Some(plan(vec![hold_until(waits_on(30, 0))])), None);
    assert!(
        hostile[0].contains("'Feind' is not a friendly group"),
        "{hostile:?}"
    );
}

#[test]
fn steps_the_named_plan_lacks_are_refused_in_steps_and_triggers() {
    let missing = standing_issues(
        Some(plan(vec![hold_until(after_bound(1))])),
        one_step_bound(),
    );
    assert!(missing[0].contains("'Bound' has no step 2"), "{missing:?}");
    let no_plan = standing_issues(Some(plan(vec![hold_until(after_bound(0))])), None);
    assert!(no_plan[0].contains("'Bound' has no plan"), "{no_plan:?}");
    let mut trigger = plan(vec![hold_until(StepCompletion::Immediate)]);
    trigger.contingencies.push(ContingencyBranch {
        label: "Plan B".into(),
        trigger: ContingencyTrigger::GroupStepCompleted {
            group_id: BOUND,
            step_index: 3,
        },
        steps: vec![advance(60.5, 50.5)],
    });
    let in_trigger = standing_issues(Some(trigger), one_step_bound());
    assert!(
        in_trigger[0].contains("'Bound' has no step 4"),
        "{in_trigger:?}"
    );
}

#[test]
fn plans_waiting_on_each_other_in_a_loop_are_refused() {
    // Base step 2 waits on bound step 2, which waits on base step 2: neither ever completes.
    let base = plan(vec![advance(20.5, 50.5), hold_until(after_bound(1))]);
    let bound = plan(vec![advance(20.5, 10.5), hold_until(waits_on(BASE, 1))]);
    let issues = standing_issues(Some(base), Some(bound));
    assert_eq!(issues.len(), 2, "both plans are in the loop: {issues:?}");
    assert!(
        issues.iter().all(|m| m.contains("wait on each other")),
        "{issues:?}"
    );
}

#[test]
fn crossed_waits_that_can_both_complete_are_accepted() {
    // Base step 2 waits on bound step 1; bound step 2 waits on base step 1. Both first steps
    // complete on their own, so neither squad waits forever.
    let base = plan(vec![advance(20.5, 50.5), hold_until(after_bound(0))]);
    let bound = plan(vec![advance(20.5, 10.5), hold_until(waits_on(BASE, 0))]);
    assert!(standing_issues(Some(base), Some(bound)).is_empty());
}

#[test]
fn live_orders_are_checked_against_the_plan_the_other_squad_follows() {
    let mut g_bound = group(BOUND, "Bound", 0, 21);
    g_bound.standing_plan = Some(plan(vec![
        advance(40.5, 10.5),
        hold_until(waits_on(BASE, 0)),
    ]));
    let mut g_base = group(BASE, "Base", 0, 11);
    g_base.standing_plan = Some(plan(vec![hold_until(StepCompletion::Immediate)]));
    let mut sc = scenario(
        vec![g_base, g_bound],
        vec![soldier(1, 0, p(6.5, 30.5), None)],
    );
    sc.units[5].definition_id = "fr-officer-1914".into();
    sc.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    let mut battle = Battle::new(sc).unwrap();
    battle.step();
    let order = |steps: Vec<OrderStep>| OrderInput {
        target: OrderTarget::Group { group_id: BASE },
        payload: steps[0].payload,
        plan: Some(plan(steps)),
    };
    let missing = battle.check_order(&order(vec![hold_until(after_bound(2))]));
    assert!(
        missing
            .as_ref()
            .unwrap_err()
            .contains("'Bound' has no step 3"),
        "{missing:?}"
    );
    // Bound step 2 waits on the base's step 1, so the base cannot wait on bound step 2.
    let looped = battle.check_order(&order(vec![hold_until(after_bound(1))]));
    assert!(
        looped.as_ref().unwrap_err().contains("wait on each other"),
        "{looped:?}"
    );
    assert_eq!(
        battle.check_order(&order(vec![hold_until(after_bound(0))])),
        Ok(())
    );
}
