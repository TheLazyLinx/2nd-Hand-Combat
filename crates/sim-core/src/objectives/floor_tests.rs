//! ADR 0031 §4: an objective zone takes at least `MIN_CONSOLIDATION_SECONDS` of uncontested
//! control to capture, whatever shorter `holdSeconds` the scenario authors; a longer authored
//! hold is kept.

use super::*;
use crate::objectives::MIN_CONSOLIDATION_SECONDS;

/// One unarmed French soldier already standing in a neutral zone of `hold_seconds`; the German
/// sits sealed behind a wall, so nothing contests it.
fn held_zone_battle(hold_seconds: f64) -> Battle {
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(wall(20, 0, 1, 20));
    Battle::new(Scenario {
        objective_zones: vec![circle_zone(
            1,
            "Farm",
            pt(10.0, 10.0),
            4.0,
            hold_seconds,
            None,
        )],
        time_limit: Some(300.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                unarmed_holder(1, 0, 10.0, 10.0, None),
                unarmed_holder(2, 1, 30.0, 10.0, None),
            ],
        )
    })
    .expect("valid scenario")
}

/// Steps until the battle ends, returning the capture time in seconds.
fn capture_time(mut battle: Battle) -> f64 {
    while !battle.is_finished() {
        battle.step();
    }
    let result = battle.result().expect("finished");
    assert_eq!(result.reason, ResultReason::Objective);
    assert_eq!(result.winner, Some(0));
    result.elapsed
}

#[test]
fn a_short_authored_hold_still_takes_the_consolidation_floor() {
    let mut battle = held_zone_battle(5.0);
    // Past the authored 5 s, the zone is only a fraction of the way to captured.
    for _ in 0..200 {
        battle.step();
    }
    let zone = battle.snapshot().objectives[0].clone();
    assert!(!battle.is_finished(), "a 10 s stay must not take the zone");
    assert_eq!(zone.owner, None);
    assert!((zone.progress - 10.0 / MIN_CONSOLIDATION_SECONDS).abs() < 1e-6);

    let elapsed = capture_time(battle);
    assert!(
        (elapsed - MIN_CONSOLIDATION_SECONDS).abs() < 1e-6,
        "captured at {elapsed} s"
    );
}

#[test]
fn a_longer_authored_hold_is_kept() {
    let elapsed = capture_time(held_zone_battle(60.0));
    assert!((elapsed - 60.0).abs() < 1e-6, "captured at {elapsed} s");
}
