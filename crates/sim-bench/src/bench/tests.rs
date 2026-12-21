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

#[test]
fn accepted_rows_are_held_to_their_mean_p99_and_worst_limits() {
    for (name, _, l) in ACCEPTED_LIMITS {
        let row = |mean, p99, worst, over| evaluate_budget(&sample(name, mean, p99, worst, over));
        assert!(
            matches!(
                row(l.mean_ms, l.p99_ms, l.worst_ms, 0),
                BudgetStatus::AcceptedException(_)
            ),
            "{name}: at its limits"
        );
        for (missed, status) in [
            ("mean", row(l.mean_ms + 0.1, l.p99_ms, l.worst_ms, 0)),
            ("p99", row(l.mean_ms, l.p99_ms + 0.1, l.worst_ms, 0)),
            ("worst", row(l.mean_ms, l.p99_ms, l.worst_ms + 0.1, 0)),
            (">50ms", row(l.mean_ms, l.p99_ms, l.worst_ms, 1)),
        ] {
            let BudgetStatus::Fail(reason) = status else {
                panic!("{name}: {missed} over its limit passes");
            };
            assert!(reason.starts_with(missed), "{name}: {reason}");
        }
    }
}

/// The row measures wide investigation searches, so its quick run must get past the first ones.
#[test]
fn quick_vaux_loose_run_reaches_the_first_investigations() {
    let mut b = Battle::new(vaux_loose_scenario()).unwrap();
    let first = (1..=VAUX_LOOSE_QUICK_STEPS).find(|_| {
        b.step();
        let units = b.snapshot().units;
        units.iter().any(|u| u.behavior == Behavior::Investigating)
    });
    let first = first.expect("nobody investigates in the quick run");
    assert!(first + 200 <= VAUX_LOOSE_QUICK_STEPS, "first at {first}");
}

#[test]
fn hamlet_shelling_row_changes_the_ground_while_its_battery_fires() {
    let mut b = Battle::new(hamlet_shelling_scenario()).unwrap();
    for _ in 0..600 {
        b.step();
    }
    let delta = b.viewer_frame(&Viewer::AllSeeing).terrain_delta().clone();
    assert!(delta.revision >= 4, "{} terrain changes", delta.revision);
    assert!(delta.walls.iter().any(|w| w.1 == 0), "a wall falls");
}
