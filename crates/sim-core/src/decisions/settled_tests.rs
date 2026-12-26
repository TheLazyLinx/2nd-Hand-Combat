//! A halted man with a pit or cover stays in it (`settled`), a halted squad keeps its front, and
//! nobody sets off for a step, turns back half way, or leaves the moment the enemy ducks.

use super::super::{decide, Decision, DecisionInput};
use crate::{
    earthworks::ScrapeCover,
    formations::FormationDirective,
    test_builders::hold_soldier,
    types::*,
    unit::{Body, ThreatInfo, Unit},
};

const ENEMY: Point = Point { x: 80.5, y: 20.5 };

/// A French rifleman at (20.5, 20.5), whom the enemy at `ENEMY` has shown himself to.
fn man(mission: Mission) -> Unit {
    let at = Point { x: 20.5, y: 20.5 };
    let mut u = Unit::new(hold_soldier(1, 0, "fr-infantry-1914", at, None));
    u.doctrine.mission = mission;
    u.doctrine.formation_over_cover = false;
    u.doctrine.engagement_distance = 200.0;
    u.doctrine.position_preference = PositionPreference::Cover;
    u.perception.remember_for_test(ENEMY, 0);
    u
}

/// Open ground, with a low wall a pace in front of the man if `wall`.
fn ground(wall: bool) -> ArenaMap {
    let mut map = ArenaMap::flat(120, 40);
    map.patrol.clear();
    if wall {
        map.obstacles.push(low_wall(21, 18));
    }
    map
}

fn low_wall(x: u32, y: u32) -> Obstacle {
    Obstacle {
        x,
        y,
        width: 1,
        height: 5,
        height_metres: 0.9,
    }
}

/// What he knows, with his place in the line `off` metres behind him.
fn input(u: &Unit, sees: bool, off: Option<f64>, marching: bool) -> DecisionInput<'_> {
    let body = Body::upright(u.def);
    DecisionInput {
        unit: u,
        visible_enemy: sees.then_some(ThreatInfo {
            position: ENEMY,
            body,
        }),
        allies: &[],
        tick: 1,
        visible_enemy_revealed: false,
        visible_enemy_since: 0,
        formation: off.map(|off| FormationDirective {
            slot: Some(Point {
                x: u.nav.position.x - off,
                y: u.nav.position.y,
            }),
            formation_over_cover: u.doctrine.formation_over_cover,
            hold_in_place: false,
            wait_on_leader: false,
            leader_charging: false,
            leader_moving: marching,
        }),
        order: None,
        mount: None,
        investigation_search_allowed: true,
    }
}

/// What he does about it.
fn decision(u: &Unit, map: &ArenaMap, sees: bool, off: Option<f64>, marching: bool) -> Decision {
    decide(
        &input(u, sees, off, marching),
        map,
        PatrolDirection::Forward,
    )
}

#[test]
fn a_man_in_cover_does_not_leave_it_to_tidy_the_line() {
    let (open, wall) = (ground(false), ground(true));
    let mut u = man(Mission::Hold);
    for off in [2.0, 9.0] {
        assert!(
            decision(&u, &open, false, Some(off), false).goal.is_some(),
            "in the open he goes back to his place {off} m away"
        );
        assert_eq!(
            decision(&u, &wall, false, Some(off), false).goal,
            None,
            "behind the wall he stays, {off} m out of place"
        );
    }
    assert!(
        decision(&u, &wall, false, Some(20.0), false).goal.is_some(),
        "he rejoins a squad that is well away"
    );
    assert!(
        decision(&u, &wall, false, Some(9.0), true).goal.is_some(),
        "he goes when the squad marches"
    );
    u.doctrine.formation_over_cover = true;
    assert!(
        decision(&u, &wall, false, Some(9.0), false).goal.is_some(),
        "Close Order keeps its ranks"
    );
}

#[test]
fn a_man_in_his_pit_does_not_leave_it_for_a_wall_nearby() {
    let mut map = ground(false);
    map.obstacles.push(low_wall(22, 23));
    let mut u = man(Mission::Hold);
    let pit = |fx| {
        Some(ScrapeCover {
            facing: Some((fx, 0.0)),
        })
    };
    let goal = |u: &Unit| decision(u, &map, true, None, false).goal;
    assert!(goal(&u).is_some(), "in the open he takes the wall");
    u.combat.scrape = pit(1.0);
    assert_eq!(goal(&u), None, "dug in, he stays and fires");
    u.combat.scrape = pit(-1.0);
    assert!(goal(&u).is_some(), "a berm on the wrong side holds nobody");
}

#[test]
fn a_man_dug_in_on_his_post_does_not_climb_out_to_look_for_a_lost_enemy() {
    // A high wall hides the enemy; from beside it he could be seen again.
    let mut map = ground(false);
    map.obstacles.push(Obstacle {
        x: 24,
        y: 18,
        width: 1,
        height: 5,
        height_metres: 3.0,
    });
    let mut u = man(Mission::Hold);
    let looks = |u: &Unit| decision(u, &map, false, None, false).behavior;
    assert_eq!(looks(&u), Behavior::Investigating, "he steps out to look");
    u.combat.scrape = Some(ScrapeCover { facing: None });
    assert_eq!(looks(&u), Behavior::Defending, "dug in, he waits");
    u.doctrine.mission = Mission::Patrol;
    assert_eq!(
        looks(&u),
        Behavior::Investigating,
        "a patrol does not wait in its pits"
    );
}

#[test]
fn a_man_on_his_way_to_look_keeps_going_while_he_waits_for_a_route() {
    let mut map = ground(false);
    map.obstacles.push(Obstacle {
        x: 24,
        y: 18,
        width: 1,
        height: 5,
        height_metres: 3.0,
    });
    let mut u = man(Mission::Hold);
    let started = decision(&u, &map, false, None, false);
    assert_eq!(started.behavior, Behavior::Investigating);
    let goal = started.goal.expect("somewhere to look from");
    let deferred = |u: &Unit| {
        let input = DecisionInput {
            investigation_search_allowed: false,
            ..input(u, false, None, false)
        };
        decide(&input, &map, PatrolDirection::Forward)
    };
    assert_ne!(
        deferred(&u).behavior,
        Behavior::Investigating,
        "not yet begun, he waits his turn for a search"
    );
    u.combat.behavior = Behavior::Investigating;
    u.nav.goal = Some(goal);
    let next = deferred(&u);
    assert_eq!(next.behavior, Behavior::Investigating);
    assert_eq!(next.goal, Some(goal), "the same spot, not turned back");
}

#[test]
fn a_man_left_a_pace_behind_waits_until_there_is_a_walk_worth_starting() {
    let open = ground(false);
    let mut u = man(Mission::Hold);
    let goal = |u: &Unit, off| decision(u, &open, false, Some(off), true).goal;
    assert_eq!(goal(&u, 1.0), None, "standing, he lets the squad get ahead");
    assert!(goal(&u, 1.5).is_some(), "then he sets off");
    u.nav.movement_multiplier = 1.0;
    assert!(goal(&u, 1.0).is_some(), "walking, he keeps up");
}

#[test]
fn a_man_on_his_way_to_cover_does_not_stop_in_the_open_when_the_enemy_ducks() {
    let mut map = ground(false);
    map.obstacles.push(low_wall(22, 23));
    let mut u = man(Mission::Hold);
    let started = decision(&u, &map, true, Some(0.0), false);
    assert_eq!(
        started.behavior,
        Behavior::Advancing,
        "he makes for the wall"
    );
    let goal = started.goal.expect("a spot behind the wall");
    assert_eq!(
        decision(&u, &map, false, Some(0.0), false).goal,
        None,
        "with nobody in sight he would not have set out"
    );
    u.combat.behavior = Behavior::Advancing;
    u.nav.goal = Some(goal);
    assert_eq!(
        decision(&u, &map, false, Some(0.0), false).goal,
        Some(goal),
        "on his way, he goes on to it"
    );
    assert_ne!(
        decision(&u, &map, false, Some(30.0), false).goal,
        Some(goal),
        "but not once his squad is well away"
    );
}

#[test]
fn a_halted_man_watches_for_an_enemy_who_ducked_before_he_moves_on() {
    let mut map = ground(false);
    map.patrol = vec![Point { x: 110.5, y: 20.5 }];
    let mut u = man(Mission::Patrol);
    u.perception.last_contact = 1;
    let after = |u: &Unit, seconds: f64| {
        let input = DecisionInput {
            tick: 1 + (seconds / crate::definitions::STEP).round() as u32,
            ..input(u, false, None, false)
        };
        decide(&input, &map, PatrolDirection::Forward)
    };
    let watching = after(&u, 3.0);
    assert_eq!(
        (watching.behavior, watching.goal),
        (Behavior::Defending, None)
    );
    assert!(after(&u, 6.0).goal.is_some(), "then he goes after him");
    u.nav.goal = Some(map.patrol[0]);
    assert!(after(&u, 3.0).goal.is_some(), "a man on the move goes on");
}
