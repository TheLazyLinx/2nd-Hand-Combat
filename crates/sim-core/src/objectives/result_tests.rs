//! BAL-4: a time-limit objective victory is reported as held when the winner kept only zones it
//! owned from the start, and as captured when it took any of them; the winner rule is unchanged.

use super::*;

const TIME_LIMIT_S: f64 = 30.0;
const ZONE_A: Point = Point { x: 30.0, y: 5.0 };
const ZONE_B: Point = Point { x: 30.0, y: 15.0 };
/// Zone C, off to the attacker's side and never entered.
const ZONE_C: Point = Point { x: 10.0, y: 17.0 };
const AWAY: Point = Point { x: 5.0, y: 10.0 };

/// Zones A, B and C with the given starting owners; one unarmed soldier per side.
fn zone_battle(a_owner: Option<u32>, b_owner: Option<u32>, c_owner: Option<u32>) -> Battle {
    Battle::new(Scenario {
        map: ArenaMap::flat(40, 20),
        seed: 4,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![
            circle_zone(1, "A", ZONE_A, 4.0, 5.0, a_owner),
            circle_zone(2, "B", ZONE_B, 4.0, 5.0, b_owner),
            circle_zone(3, "C", ZONE_C, 2.0, 5.0, c_owner),
        ],
        units: vec![
            unarmed_holder(1, 0, AWAY.x, AWAY.y, None),
            unarmed_holder(2, 1, ZONE_B.x, ZONE_B.y, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(TIME_LIMIT_S),
    })
    .expect("valid scenario")
}

/// Runs to the end, placing soldier 1 and soldier 2 where `at(seconds)` says each tick.
fn run(mut battle: Battle, at: impl Fn(f64) -> (Point, Point)) -> BattleResult {
    while !battle.is_finished() {
        let (p1, p2) = at(battle.tick() as f64 * crate::definitions::STEP);
        let units = battle.units_mut_for_test();
        units[0].nav.position = p1;
        units[1].nav.position = p2;
        battle.step();
    }
    battle.result().expect("finished").clone()
}

#[test]
fn a_side_that_keeps_every_zone_it_started_with_wins_by_holding_them() {
    let result = run(zone_battle(Some(1), Some(1), None), |_| (AWAY, ZONE_B));
    assert_eq!(result.winner, Some(1));
    assert_eq!(result.reason, ResultReason::ObjectiveHeld);
    assert!((result.elapsed - TIME_LIMIT_S).abs() < 1e-6);
}

#[test]
fn a_zone_lost_and_retaken_makes_the_same_win_a_capture() {
    // The attacker takes A in 5 s, then the defender retakes it (5 s) and keeps both zones.
    let result = run(zone_battle(Some(1), Some(1), None), |t| {
        if t < 6.0 {
            (ZONE_A, ZONE_B)
        } else {
            (AWAY, ZONE_A)
        }
    });
    assert_eq!(result.winner, Some(1), "the winner rule is unchanged");
    assert_eq!(result.reason, ResultReason::Objective);
}

#[test]
fn a_side_that_adds_a_neutral_zone_to_its_own_wins_by_capture_at_the_time_limit() {
    // Defender: B, then A taken from neutral (2 zones); attacker: C. Nobody owns all three, so
    // the battle runs to the time limit.
    let result = run(zone_battle(None, Some(1), Some(0)), |_| (AWAY, ZONE_A));
    assert_eq!(result.winner, Some(1));
    assert_eq!(result.reason, ResultReason::Objective);
    assert!((result.elapsed - TIME_LIMIT_S).abs() < 1e-6);
}
