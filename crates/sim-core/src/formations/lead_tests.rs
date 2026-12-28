//! A squad on the march walks on without stopping (`lead`), and halts with its leader.

use super::{super::tests::make_squad_scenario, ahead};
use crate::{definitions::STEP, test_builders::hold_soldier, types::*, unit::Unit, Battle};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[test]
fn he_aims_where_his_place_will_be_and_never_past_the_leaders_goal() {
    let mut leader = Unit::new(hold_soldier(1, 0, "fr-infantry-1914", pt(20.5, 10.5), None));
    let place = pt(17.5, 12.5);
    assert_eq!(ahead(place, &leader), place, "the leader stands");
    leader.nav.goal = Some(pt(60.5, 10.5));
    assert_eq!(ahead(place, &leader), place, "he has yet to set off");
    leader.nav.movement_multiplier = 1.0;
    let aim = ahead(place, &leader);
    assert!(aim.x > place.x + 1.0 && aim.x < place.x + 4.0, "{aim:?}");
    assert_eq!(aim.y, place.y);
    leader.nav.goal = Some(pt(21.5, 10.5));
    assert_eq!(ahead(place, &leader), pt(18.5, 12.5), "a pace to go");
}

#[test]
fn a_marching_squad_does_not_stop_and_start() {
    let mut map = ArenaMap::flat(160, 50);
    map.obstacles.push(Obstacle {
        x: 150,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let men: Vec<(u32, Point)> = (1..=8)
        .map(|i| (i, pt(30.5 - 1.8 * f64::from(i), 25.5)))
        .collect();
    let doctrine = |mission| DoctrineOverrides {
        mission: Some(mission),
        formation: Some(Formation::Line),
        ..Default::default()
    };
    let mut sc = make_squad_scenario(
        map,
        3,
        doctrine(Mission::Patrol),
        &men,
        &[(100, pt(155.5, 25.5))],
        doctrine(Mission::Hold),
    );
    sc.groups[0].standing_plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::MoveAdvance {
                destination: pt(110.5, 25.5),
                route: None,
            },
            advance_when: StepCompletion::OnArrival { radius_m: 3.0 },
        }],
        contingencies: vec![],
    });
    let mut b = Battle::new(sc).unwrap();
    // Under way, and well short of the end.
    while b.units_for_test()[0].nav.position.x < 40.0 {
        b.step();
        assert!(b.elapsed() < 60.0, "the leader never set off");
    }
    let mut halts = 0;
    let mut walking = [true; 8];
    while b.units_for_test()[0].nav.position.x < 90.0 {
        b.step();
        assert!(b.elapsed() < 200.0, "the leader stopped");
        for (was, u) in walking.iter_mut().zip(b.units_for_test()) {
            let now = u.nav.movement_multiplier > 0.0;
            halts += u32::from(*was && !now);
            *was = now;
        }
    }
    let seconds = b.elapsed();
    assert!(
        halts <= 7,
        "{halts} halts by {seconds:.0} s ({STEP} s steps)"
    );
}

/// Round the end of a wall the squad's way bends, so men reach the spot they made for before their
/// next turn to decide. They go on at once and do not wait there while the leader walks away.
#[test]
fn nobody_waits_where_he_has_come_to_while_his_leader_walks_on() {
    let wall = |x, y, height| Obstacle {
        x,
        y,
        width: 1,
        height,
        height_metres: 3.0,
    };
    let mut map = ArenaMap::flat(130, 60);
    map.obstacles
        .extend([wall(50, 12, 48), wall(75, 0, 48), wall(122, 0, 60)]);
    let men: Vec<(u32, Point)> = (1..=8)
        .map(|i| (i, pt(30.5 - 1.8 * f64::from(i), 30.5)))
        .collect();
    let doctrine = |mission, formation| DoctrineOverrides {
        mission: Some(mission),
        formation: Some(formation),
        ..Default::default()
    };
    let mut sc = make_squad_scenario(
        map,
        3,
        doctrine(Mission::Patrol, Formation::Column),
        &men,
        &[(100, pt(126.5, 30.5))],
        doctrine(Mission::Hold, Formation::Loose),
    );
    sc.groups[0].standing_plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::MoveAdvance {
                destination: pt(110.5, 30.5),
                route: None,
            },
            advance_when: StepCompletion::OnArrival { radius_m: 3.0 },
        }],
        contingencies: vec![],
    });
    let mut b = Battle::new(sc).unwrap();
    let mut waited = [0; 8];
    while b.units_for_test()[0].nav.position.x < 100.0 {
        b.step();
        assert!(b.elapsed() < 200.0, "the leader stopped");
        let units = b.units_for_test();
        if !units[0].en_route() {
            continue;
        }
        for (ticks, u) in waited.iter_mut().zip(units).skip(1) {
            let there = u.nav.goal.is_some() && !u.en_route();
            *ticks += u32::from(there && u.nav.movement_multiplier == 0.0);
        }
    }
    assert_eq!(waited, [0; 8], "ticks each man stood where he had come to");
}
