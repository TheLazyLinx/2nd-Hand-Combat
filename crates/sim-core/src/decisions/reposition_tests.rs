//! A man takes up a spot he can fire from, not one from which he can only see (`reposition`,
//! `engage`).

use super::super::{decide, Decision, DecisionInput};
use crate::{
    morale::posture_def,
    test_builders::hold_soldier,
    types::*,
    unit::{Body, ThreatInfo, Unit},
};

const ENEMY: Point = Point { x: 80.5, y: 20.5 };

/// A rifleman at (20.5, 20.5) who engages out to `range` metres.
fn man(mission: Mission, range: f64) -> Unit {
    let at = Point { x: 20.5, y: 20.5 };
    let mut u = Unit::new(hold_soldier(1, 0, "fr-infantry-1914", at, None));
    u.doctrine.mission = mission;
    u.doctrine.engagement_distance = range;
    u
}

/// Open ground with a wall `height` metres high at `x`.
fn ground(x: u32, height: f64) -> ArenaMap {
    let mut map = ArenaMap::flat(120, 40);
    map.patrol = vec![Point { x: 110.5, y: 20.5 }];
    map.obstacles.push(Obstacle {
        x,
        y: 18,
        width: 1,
        height: 5,
        height_metres: height,
    });
    map
}

/// What `u` does at tick 400 when he has long had an enemy at `ENEMY` in view, whose stance is
/// `stance`.
fn seeing(u: &Unit, map: &ArenaMap, stance: Stance) -> Decision {
    seeing_at(u, map, ENEMY, stance, 0)
}

fn seeing_at(u: &Unit, map: &ArenaMap, position: Point, stance: Stance, since: u32) -> Decision {
    let input = DecisionInput {
        unit: u,
        visible_enemy: Some(ThreatInfo {
            position,
            body: Body::upright(posture_def(u.standing_def, stance)),
        }),
        allies: &[],
        tick: 400,
        visible_enemy_revealed: false,
        visible_enemy_since: since,
        formation: None,
        order: None,
        mount: None,
        investigation_search_allowed: true,
    };
    decide(&input, map, PatrolDirection::Forward)
}

#[test]
fn a_man_who_sees_over_a_wall_but_cannot_fire_over_it_leaves_it() {
    for mission in [Mission::Hold, Mission::Patrol] {
        let mut u = man(mission, 200.0);
        let goal = |u: &Unit, height| seeing(u, &ground(21, height), Stance::Standing).goal;
        assert_eq!(goal(&u, 1.2), None, "he fires over this one");
        let spot = goal(&u, 1.5).expect("somewhere to fire from");
        assert!(
            spot.y < 18.0 || spot.y > 23.0 || spot.x > 22.0,
            "clear of the wall, not at {spot:?}"
        );
        assert_eq!(
            seeing_at(&u, &ground(21, 1.5), ENEMY, Stance::Standing, 300).goal,
            None,
            "the enemy has only just come into view"
        );
        u.combat.fire_target = Some((9, 390));
        assert_eq!(goal(&u, 1.5), None, "he has just had somebody to fire at");
    }
}

#[test]
fn a_man_does_not_leave_his_spot_because_the_enemy_keeps_low() {
    // A step aside would open a shot past the end of the enemy's short wall.
    let u = man(Mission::Hold, 200.0);
    let mut map = ground(39, 1.1);
    (map.obstacles[0].y, map.obstacles[0].height) = (20, 1);
    let enemy = Point { x: 41.5, y: 20.5 };
    assert_eq!(seeing_at(&u, &map, enemy, Stance::Kneeling, 0).goal, None);
}

#[test]
fn a_man_lying_down_picks_the_spot_to_close_in_on_by_what_he_will_see_on_his_feet() {
    // A high wall bars the straight way, and a low one hides the enemy from a man lying down.
    let mut map = ground(40, 3.0);
    map.obstacles.push(Obstacle {
        x: 53,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 0.9,
    });
    let mut u = man(Mission::Patrol, 30.0);
    let on_his_feet = seeing(&u, &map, Stance::Standing).goal;
    assert!(on_his_feet.is_some());
    u.def = posture_def(u.standing_def, Stance::Prone);
    assert_eq!(seeing(&u, &map, Stance::Standing).goal, on_his_feet);
}

#[test]
fn a_man_told_to_hold_does_not_walk_round_a_long_wall_to_a_spot_behind_it() {
    // He stands east of a long wall. The enemy comes from his rear, so the wall's west side, a few
    // metres off, would shelter him; the way there leads round the wall's end.
    let mut map = ArenaMap::flat(120, 80);
    map.patrol = vec![Point { x: 110.5, y: 40.5 }];
    let mut wall = |y, height| {
        map.obstacles.push(Obstacle {
            x: 18,
            y,
            width: 1,
            height,
            height_metres: 1.1,
        })
    };
    wall(28, 25);
    let behind_it = |mission| {
        let mut u = man(mission, 200.0);
        u.placement.position.y = 40.5;
        u.nav.position.y = 40.5;
        let enemy = Point { x: 80.5, y: 40.5 };
        seeing_at(&u, &map, enemy, Stance::Standing, 0).goal
    };
    let spot = behind_it(Mission::Patrol).expect("a man free to roam goes there");
    assert!(spot.x < 18.0 && spot.distance(Point { x: 20.5, y: 40.5 }) < 10.0);
    assert_eq!(behind_it(Mission::Hold), None);
}
