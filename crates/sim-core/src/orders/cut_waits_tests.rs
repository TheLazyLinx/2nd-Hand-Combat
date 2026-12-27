//! Plans that wait on a squad lost in an earlier battle.

use super::*;

fn word(group_id: u32, step_index: u32) -> StepCompletion {
    StepCompletion::OnGroupStepCompleted {
        group_id,
        step_index,
    }
}

fn step(advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload: OrderPayload::Hold { position: None },
        advance_when,
    }
}

fn branch(trigger: ContingencyTrigger, until: StepCompletion) -> ContingencyBranch {
    ContingencyBranch {
        label: "Plan B".into(),
        trigger,
        steps: vec![step(until), step(StepCompletion::Immediate)],
    }
}

fn squad(id: u32, until: &[StepCompletion]) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Squad {id}"),
        faction: 0,
        parent: None,
        leader: None,
        doctrine: DoctrineOverrides::default(),
        standing_plan: Some(OrderPlan {
            steps: until.iter().copied().map(step).collect(),
            contingencies: vec![],
        }),
    }
}

fn waits(g: &GroupDefinition) -> Vec<StepCompletion> {
    let plan = g.standing_plan.as_ref().unwrap();
    plan.steps.iter().map(|s| s.advance_when).collect()
}

const DONE: StepCompletion = StepCompletion::Immediate;
const SOON: StepCompletion = StepCompletion::AfterSeconds { seconds: 5.0 };

/// Squad 9 is gone. Squad 1 waits on it at its second step, squad 2 on that step of squad 1, and
/// squad 3 on squad 1's first step, which still comes.
#[test]
fn a_wait_on_a_lost_squad_ends_the_plan_there_and_so_do_waits_on_that_plan() {
    let mut groups = vec![
        squad(2, &[SOON, SOON, word(1, 1), DONE]),
        squad(1, &[SOON, word(9, 0), DONE]),
        squad(3, &[word(1, 0), DONE]),
    ];
    cut_waits_on_the_missing(&mut groups, 0);
    assert_eq!(waits(&groups[0]), [SOON, SOON, DONE]);
    assert_eq!(waits(&groups[1]), [SOON, DONE]);
    assert_eq!(waits(&groups[2]), [word(1, 0), DONE]);
}

#[test]
fn a_contingency_on_a_lost_squad_is_dropped_and_the_others_stay() {
    let on = |group_id| ContingencyTrigger::GroupStepCompleted {
        group_id,
        step_index: 0,
    };
    let mut groups = vec![squad(1, &[DONE]), squad(2, &[SOON, DONE])];
    groups[0].standing_plan.as_mut().unwrap().contingencies =
        vec![branch(on(9), DONE), branch(on(2), word(9, 0))];
    cut_waits_on_the_missing(&mut groups, 0);
    let left = &groups[0].standing_plan.as_ref().unwrap().contingencies;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].trigger, on(2));
    assert_eq!(left[0].steps, [step(DONE)]);
}

#[test]
fn a_wait_on_a_step_that_never_was_is_left_for_validation() {
    let mut groups = vec![squad(1, &[word(2, 3), DONE]), squad(2, &[DONE])];
    let before = groups.clone();
    cut_waits_on_the_missing(&mut groups, 0);
    assert_eq!(waits(&groups[0]), waits(&before[0]));
}
