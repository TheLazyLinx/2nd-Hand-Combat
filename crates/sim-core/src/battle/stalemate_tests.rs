//! A battle in which nothing happens for `STALEMATE_SECONDS` ends itself, crediting whoever holds
//! more objectives, and never while someone moves or shoots or something is still due (#133). One
//! fought for `FRUITLESS_SECONDS` without a man lost ends in the same way (#208).

use super::*;
use crate::{
    test_builders::{hold_soldier, scenario},
    types::*,
};

const GROUP: u32 = 5;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Two Frenchmen and a German who hold their ground with a high wall between the sides.
fn idle_field() -> Scenario {
    let mut map = ArenaMap::flat(80, 20);
    map.obstacles.push(Obstacle {
        x: 40,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 3.0,
    });
    Scenario {
        groups: vec![GroupDefinition {
            id: GROUP,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        ..scenario(
            map,
            vec![
                hold_soldier(1, 0, "fr-infantry-1914", pt(5.5, 8.5), Some(GROUP)),
                hold_soldier(2, 0, "fr-infantry-1914", pt(5.5, 11.5), Some(GROUP)),
                hold_soldier(3, 1, "de-infantry-1914", pt(75.5, 10.5), None),
            ],
        )
    }
}

fn zone(id: u32, x: f64, owner: Option<u32>) -> ObjectiveZoneDefinition {
    ObjectiveZoneDefinition {
        id,
        name: format!("Zone {id}"),
        shape: ObjectiveZoneShape::Circle {
            center: pt(x, 10.5),
            radius: 3.0,
        },
        hold_seconds: 60.0,
        initial_owner: owner,
    }
}

fn with_plan(steps: Vec<OrderStep>, contingencies: Vec<ContingencyBranch>) -> Scenario {
    let mut s = idle_field();
    s.groups[0].standing_plan = Some(OrderPlan {
        steps,
        contingencies,
    });
    s
}

fn hold(advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload: OrderPayload::Hold { position: None },
        advance_when,
    }
}

fn walk_to(x: f64, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload: OrderPayload::MoveAdvance {
            destination: pt(x, 10.5),
            route: Some(RoutePreference::Fastest),
        },
        advance_when,
    }
}

/// Steps to the end, or to `seconds`; `None` when the battle was still going then.
fn run(battle: &mut Battle, seconds: f64) -> Option<BattleResult> {
    while !battle.is_finished() && battle.elapsed() < seconds {
        battle.step();
    }
    battle.result().cloned()
}

fn start(s: Scenario) -> Battle {
    Battle::new(s).expect("valid scenario")
}

#[test]
fn an_idle_battle_without_objectives_ends_as_a_draw() {
    let result = run(&mut start(idle_field()), 600.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Stalemate);
    assert_eq!(result.winner, None);
    assert!(result.elapsed >= STALEMATE_SECONDS && result.elapsed < STALEMATE_SECONDS + 30.0);
}

#[test]
fn a_stalemate_credits_whoever_holds_more_objectives() {
    let mut s = idle_field();
    s.objective_zones = vec![
        zone(1, 20.5, Some(1)),
        zone(2, 60.5, Some(1)),
        zone(3, 30.5, Some(0)),
    ];
    let result = run(&mut start(s), 600.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Stalemate);
    assert_eq!(result.winner, Some(1));
}

#[test]
fn equal_objectives_make_a_stalemate_a_draw() {
    let mut s = idle_field();
    s.objective_zones = vec![zone(1, 20.5, Some(0)), zone(2, 60.5, Some(1))];
    let result = run(&mut start(s), 600.0).expect("ended");
    assert_eq!(
        (result.reason, result.winner),
        (ResultReason::Stalemate, None)
    );
}

#[test]
fn the_time_limit_still_ends_a_shorter_battle() {
    let mut s = idle_field();
    s.time_limit = Some(120.0);
    let result = run(&mut start(s), 600.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Timeout);
}

#[test]
fn a_squad_waiting_on_a_timed_step_holds_the_ending_off_until_it_has_marched() {
    let wait = STALEMATE_SECONDS + 100.0;
    let mut battle = start(with_plan(
        vec![
            hold(StepCompletion::AfterSeconds { seconds: wait }),
            walk_to(30.5, StepCompletion::OnArrival { radius_m: 3.0 }),
        ],
        vec![],
    ));
    assert_eq!(
        run(&mut battle, wait + 5.0),
        None,
        "still waiting on its step"
    );
    let result = run(&mut battle, 1200.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Stalemate);
    assert!(
        battle.units_for_test()[0].nav.position.x > 25.0,
        "it marched"
    );
    assert!(
        result.elapsed > wait + STALEMATE_SECONDS,
        "counted from the march"
    );
}

#[test]
fn a_plan_waiting_on_an_event_that_cannot_come_does_not_hold_the_ending_off() {
    let mut s = with_plan(
        vec![
            hold(StepCompletion::OnObjectiveCaptured { objective_id: 1 }),
            walk_to(30.5, StepCompletion::Immediate),
        ],
        vec![],
    );
    s.objective_zones = vec![zone(1, 60.5, Some(1))];
    let result = run(&mut start(s), 600.0).expect("ended");
    assert_eq!(
        (result.reason, result.winner),
        (ResultReason::Stalemate, Some(1))
    );
}

#[test]
fn a_timed_wait_of_a_squad_with_no_one_left_does_not_hold_the_ending_off() {
    let mut s = with_plan(
        vec![
            hold(StepCompletion::AfterSeconds { seconds: 3000.0 }),
            walk_to(30.5, StepCompletion::Immediate),
        ],
        vec![],
    );
    s.units
        .push(hold_soldier(4, 0, "fr-infantry-1914", pt(5.5, 5.5), None));
    let mut battle = start(s);
    battle.step();
    for u in &mut battle.units_mut_for_test()[..2] {
        u.vitals.hp = 0.0;
    }
    let result = run(&mut battle, 900.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Stalemate);
}

#[test]
fn one_shot_or_step_starts_the_count_again() {
    let mut watch = StalemateWatch::default();
    let window = (STALEMATE_SECONDS / STEP).round() as u32;
    for tick in 1..window {
        assert!(!watch.record(false, tick));
    }
    assert!(!watch.record(true, window));
    assert!(!watch.record(false, 2 * window - 1));
    assert!(watch.record(false, 2 * window));
}

#[test]
fn a_battery_with_a_fire_mission_holds_the_ending_off_until_it_is_shot_out() {
    let mut s = idle_field();
    s.map.battlefield = Some(Battlefield {
        rooms: vec![],
        batteries: vec![Battery {
            gun: "canon-75".into(),
            faction: 0,
            target: pt(60.5, 3.5),
            rounds: 1,
            interval_seconds: 5,
            start_seconds: 400,
            requested: true,
            ..Default::default()
        }],
    });
    let mut battle = start(s);
    assert_eq!(run(&mut battle, 399.0), None, "the battery has yet to fire");
    let result = run(&mut battle, 1200.0).expect("ended");
    assert_eq!(result.reason, ResultReason::Stalemate);
    assert!(
        result.elapsed >= 400.0 + STALEMATE_SECONDS,
        "counted from the shell"
    );
}

#[test]
fn a_quiet_officer_mode_battle_ends_when_the_player_says_so() {
    let mut s = idle_field();
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    assert_eq!(run(&mut start(s), STALEMATE_SECONDS * 2.0), None);
}

/// Once the player's officer has nobody left to command, a quiet battle ends as any other (#315).
#[test]
fn a_quiet_battle_ends_once_the_players_officer_is_the_last_of_his_side() {
    for (owner, winner) in [(None, None), (Some(1), Some(1)), (Some(0), Some(0))] {
        let mut s = idle_field();
        s.officer_mode = Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        });
        s.objective_zones = vec![zone(1, 25.5, owner)];
        let mut battle = start(s);
        let alone = STALEMATE_SECONDS * 1.5;
        assert_eq!(run(&mut battle, alone), None, "he has a man to command");
        battle.units_mut_for_test()[1].vitals.hp = 0.0;
        assert_eq!(run(&mut battle, alone + STALEMATE_SECONDS - 5.0), None);
        let result = run(&mut battle, alone + STALEMATE_SECONDS + 5.0).expect("ended");
        assert_eq!(
            (result.reason, result.winner),
            (ResultReason::Stalemate, winner)
        );
    }
}

/// The Frenchmen fire at empty ground on their side of the wall.
fn harmless_fire() -> Scenario {
    with_plan(
        vec![OrderStep {
            payload: OrderPayload::FireOnBeatenZone {
                center: pt(30.5, 10.5),
                radius: 2.0,
            },
            advance_when: StepCompletion::Immediate,
        }],
        vec![],
    )
}

#[test]
fn a_firefight_that_costs_nobody_ends_while_the_shooting_goes_on() {
    let mut s = harmless_fire();
    s.objective_zones = vec![zone(1, 60.5, Some(1))];
    let mut battle = start(s);
    let result = run(&mut battle, 1200.0).expect("ended");
    assert_eq!(
        (result.reason, result.winner),
        (ResultReason::Stalemate, Some(1))
    );
    assert!(
        result.elapsed >= FRUITLESS_SECONDS && result.elapsed < FRUITLESS_SECONDS + 30.0,
        "ended after {:.0} s",
        result.elapsed
    );
    let last = battle.stalemate.last_impact.expect("they fired");
    assert!(
        f64::from(battle.tick() - last) * STEP <= LULL_SECONDS,
        "still firing"
    );
}

/// Records `seconds` of fighting with a round every tick when `impact`; true once it is over.
fn fight(
    watch: &mut StalemateWatch,
    tick: &mut u32,
    seconds: f64,
    impact: bool,
    able: usize,
    due: bool,
) -> bool {
    (0..(seconds / STEP).round() as u32).any(|_| {
        *tick += 1;
        watch.record_fighting(impact, able, due, *tick)
    })
}

#[test]
fn only_a_loss_starts_the_count_of_fruitless_fighting_again() {
    let (mut watch, mut tick) = (StalemateWatch::default(), 0);
    assert!(!fight(&mut watch, &mut tick, 290.0, true, 20, false));
    assert!(
        !fight(&mut watch, &mut tick, 290.0, true, 19, false),
        "a loss"
    );
    assert!(
        !fight(&mut watch, &mut tick, 5.0, true, 20, false),
        "a rally"
    );
    assert!(fight(&mut watch, &mut tick, 10.0, true, 20, false));
}

#[test]
fn a_lull_or_something_due_stops_the_count_of_fruitless_fighting_for_a_while() {
    let (mut watch, mut tick) = (StalemateWatch::default(), 0);
    assert!(
        !fight(&mut watch, &mut tick, 500.0, false, 20, false),
        "no shot yet"
    );
    assert!(!fight(&mut watch, &mut tick, 200.0, true, 20, false));
    // The lull counts for its first 30 s only.
    assert!(
        !fight(&mut watch, &mut tick, 500.0, false, 20, false),
        "a lull"
    );
    assert!(
        !fight(&mut watch, &mut tick, 500.0, true, 20, true),
        "orders due"
    );
    assert!(!fight(&mut watch, &mut tick, 60.0, true, 20, false));
    assert!(fight(&mut watch, &mut tick, 15.0, true, 20, false));
}

/// `harmless_fire` in Officer Mode, with the player's officer leading the French.
fn commanded(zones: Vec<ObjectiveZoneDefinition>) -> Scenario {
    let mut s = harmless_fire();
    s.objective_zones = zones;
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    s
}

#[test]
fn the_players_enemy_breaks_off_a_firefight_that_costs_nobody() {
    let level = vec![zone(1, 20.5, Some(0)), zone(2, 60.5, Some(1))];
    for zones in [vec![], level] {
        let result = run(&mut start(commanded(zones)), 1200.0).expect("ended");
        assert_eq!(
            (result.reason, result.winner),
            (ResultReason::BrokeOff, Some(0))
        );
        assert!(result.elapsed >= FRUITLESS_SECONDS);
    }
}

#[test]
fn drawing_level_on_objectives_does_not_end_a_long_firefight_on_the_spot() {
    // The enemy is ahead, so he stays; then the French take a neutral zone and draw level.
    let zones = vec![zone(1, 60.5, Some(1)), zone(2, 5.5, None)];
    let mut s = commanded(zones);
    s.objective_zones[1].shape = ObjectiveZoneShape::Circle {
        center: pt(20.5, 16.5),
        radius: 3.0,
    };
    let mut battle = start(s);
    assert_eq!(run(&mut battle, FRUITLESS_SECONDS * 1.5), None);
    while !battle.objectives.captured_at(battle.tick()) {
        assert!(battle.elapsed() < FRUITLESS_SECONDS * 2.0, "never taken");
        battle.units_mut_for_test()[1].nav.position = pt(20.5, 16.5);
        battle.step();
    }
    let later = battle.elapsed() + 30.0;
    assert_eq!(run(&mut battle, later), None, "ended as it was taken");
    assert!(f64::from(battle.stalemate.fruitless) * STEP < 31.0);
}

/// Three sides walled off from one another; the third, with no man left, owns two of three zones.
fn with_a_destroyed_side() -> Scenario {
    let mut s = idle_field();
    let third = FactionDefinition {
        id: 2,
        name: "Third".into(),
        ..s.factions[1].clone()
    };
    s.factions.push(third);
    s.units
        .push(hold_soldier(4, 2, "de-infantry-1914", pt(75.5, 2.5), None));
    s.objective_zones = vec![
        zone(1, 20.5, Some(0)),
        zone(2, 60.5, Some(2)),
        zone(3, 50.5, Some(2)),
    ];
    s
}

#[test]
fn a_side_with_no_men_left_neither_wins_nor_counts_as_ahead_on_objectives() {
    let mut s = with_a_destroyed_side();
    s.time_limit = Some(20.0);
    let ended = |destroyed: bool| {
        let mut battle = start(s.clone());
        battle.step();
        if destroyed {
            let last = battle.units_mut_for_test().last_mut().unwrap();
            assert_eq!(last.placement.faction, 2);
            last.vitals.hp = 0.0;
        }
        run(&mut battle, 60.0).expect("ended").winner
    };
    assert_eq!(ended(false), Some(2), "he holds more while he has a man");
    assert_eq!(
        ended(true),
        Some(0),
        "of those left, only the French hold any"
    );

    let objectives = crate::objectives::ObjectiveSystem::new(&s);
    assert!(objectives.enemy_ahead(0, &[0, 1, 2]));
    assert!(!objectives.enemy_ahead(0, &[0, 1]));
}

#[test]
fn an_enemy_who_holds_more_objectives_than_the_player_stays() {
    let s = commanded(vec![zone(1, 60.5, Some(1))]);
    assert_eq!(run(&mut start(s), FRUITLESS_SECONDS * 2.0), None);
}
