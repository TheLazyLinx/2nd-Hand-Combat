//! Unit tests for the benchmark budget evaluator: pass, fail, accepted exceptions, and the
//! *Vaux* Loose Skirmish row's gate and variant.

use super::*;

fn sample(name: &str, mean_ms: f64, p99_ms: f64, worst_ms: f64, over_50ms: usize) -> BenchResult {
    BenchResult {
        name: name.into(),
        steps: 100,
        mean_ms,
        p99_ms,
        worst_ms,
        worst_tick: 1,
        worst_percept_ms: 0.0,
        worst_decide_ms: 0.0,
        worst_move_ms: 0.0,
        over_50ms,
        result_reason: "rout".into(),
        sustainment_ms: 0.0,
        perception_ms: 0.0,
        decisions_ms: 0.0,
        movement_ms: 0.0,
        post_perception_ms: 0.0,
        item_actions_ms: 0.0,
        combat_ms: 0.0,
        snapshot_json_ms: 0.0,
        snapshot_bin_ms: 0.0,
    }
}

#[test]
fn budget_evaluator_distinguishes_pass_fail_and_accepted_exceptions() {
    assert_eq!(
        evaluate_budget(&sample("training-protected", 1.0, 5.0, 12.0, 0)),
        BudgetStatus::Pass
    );
    assert!(evaluate_budget(&sample("training-protected", 1.0, 12.0, 25.0, 0)).is_fail());
    assert!(evaluate_budget(&sample("128x128-obs1500-protected", 3.0, 8.0, 15.0, 0)).is_fail());
    assert!(matches!(
        evaluate_budget(&sample("1914-fr48-vs-de32", 4.0, 8.0, 35.0, 0)),
        BudgetStatus::AcceptedException(_)
    ));
    assert!(evaluate_budget(&sample("1914-fr48-vs-de32", 4.0, 8.0, 45.0, 0)).is_fail());
    assert!(matches!(
        evaluate_budget(&sample("sweep-1000-open128", 250.0, 320.0, 320.0, 40)),
        BudgetStatus::AcceptedException(_)
    ));
}

#[test]
fn vaux_loose_row_is_gated_on_its_accepted_worst_step() {
    assert!(matches!(
        evaluate_budget(&sample(VAUX_LOOSE_ROW, 8.0, 37.0, 45.0, 0)),
        BudgetStatus::AcceptedException(_)
    ));
    assert!(evaluate_budget(&sample(VAUX_LOOSE_ROW, 8.0, 37.0, 55.0, 1)).is_fail());
    assert!(evaluate_budget(&sample(VAUX_LOOSE_ROW, 17.0, 296.0, 334.0, 93)).is_fail());
}

#[test]
fn vaux_loose_row_runs_the_loose_variant_of_the_preset() {
    let authored = crate::report1914::preset_scenario("encounter-1914");
    let loose = vaux_loose_scenario();
    assert_eq!(loose.seed, 1);
    let doctrine = |s: &Scenario| {
        serde_json::to_string(&(&s.factions, &s.groups)).expect("serialize doctrine")
    };
    assert_ne!(
        doctrine(&authored),
        doctrine(&loose),
        "the Loose Skirmish variant changes the authored faction and group doctrine"
    );
    assert!(Battle::new(loose).is_ok());
}
