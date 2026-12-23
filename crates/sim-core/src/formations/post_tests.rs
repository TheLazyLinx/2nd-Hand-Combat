//! A holding squad keeps its line where it is, however many leaders fall (`post`), and still
//! follows a new leader who marches.

use super::super::{slots::compute_heading, tests::make_squad_scenario};
use crate::{definitions::STEP, types::*, Battle};

/// Where the line stands: 2.5 m in front of its leader.
const LINE_X: f64 = 33.0;

/// A squad of `men` in Line, led by man 1, with the enemy walled off.
fn squad(men: u32, mission: Mission, orders: Option<OrderPlan>) -> Battle {
    let mut map = ArenaMap::flat(120, 50);
    map.obstacles.push(Obstacle {
        x: 110,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let place = |id| {
        let at = match id {
            1 => Point {
                x: LINE_X - 2.5,
                y: 25.5,
            },
            _ => Point {
                x: LINE_X,
                y: 25.5 + 1.5 * (f64::from(id) - 1.0 - 0.5 * f64::from(men)),
            },
        };
        (id, at)
    };
    let men: Vec<(u32, Point)> = (1..=men).map(place).collect();
    let hold = DoctrineOverrides {
        mission: Some(mission),
        formation: Some(Formation::Line),
        ..Default::default()
    };
    let mut sc = make_squad_scenario(
        map,
        3,
        hold.clone(),
        &men,
        &[(100, Point { x: 115.5, y: 25.5 })],
        hold,
    );
    sc.groups[0].standing_plan = orders;
    Battle::new(sc).unwrap()
}

fn run(b: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP).round() as u32 {
        b.step();
    }
}

fn kill(b: &mut Battle, id: u32) {
    let units = b.units_mut_for_test();
    let man = units.iter_mut().find(|u| u.placement.id == id).unwrap();
    man.vitals.hp = 0.0;
}

/// The x of every man of the squad still standing.
fn standing_x(b: &Battle) -> Vec<f64> {
    b.units_for_test()
        .iter()
        .filter(|u| u.placement.faction == 0 && u.is_combat_effective())
        .map(|u| u.nav.position.x)
        .collect()
}

#[test]
fn a_holding_line_stays_where_it_is_as_its_leaders_fall() {
    // Enough men that three leaders lost do not make the rest give way.
    const MEN: u32 = 8;
    let mut b = squad(MEN, Mission::Hold, None);
    run(&mut b, 5.0);
    for leader in [1, 2, 3] {
        kill(&mut b, leader);
        run(&mut b, 12.0);
        let xs = standing_x(&b);
        assert_eq!(xs.len(), (MEN - leader) as usize);
        assert!(
            xs.iter().all(|x| (x - LINE_X).abs() < 1.0),
            "after man {leader} fell the line should still stand at {LINE_X}, not {xs:?}"
        );
    }
}

#[test]
fn a_new_leader_ordered_forward_takes_the_line_with_him() {
    let destination = Point { x: 60.5, y: 25.5 };
    let step = |payload, seconds| OrderStep {
        payload,
        advance_when: StepCompletion::AfterSeconds { seconds },
    };
    let advance = OrderPayload::MoveAdvance {
        destination,
        route: None,
    };
    let mut b = squad(
        6,
        Mission::Patrol,
        Some(OrderPlan {
            steps: vec![
                step(OrderPayload::Hold { position: None }, 20.0),
                step(advance, 600.0),
            ],
            contingencies: vec![],
        }),
    );
    run(&mut b, 5.0);
    kill(&mut b, 1);
    run(&mut b, 12.0);
    let xs = standing_x(&b);
    assert!(
        xs.iter().all(|x| (x - LINE_X).abs() < 1.0),
        "told to hold, the line should stand at {LINE_X}, not {xs:?}"
    );
    run(&mut b, 43.0);
    let xs = standing_x(&b);
    let in_front = xs.iter().filter(|x| **x > destination.x + 1.0).count();
    assert_eq!(
        in_front,
        xs.len() - 1,
        "the line should form in front of him at {destination:?}, not {xs:?}"
    );
}

#[test]
fn a_halted_squad_keeps_its_front_unless_the_threat_is_well_off_it() {
    let mut b = squad(6, Mission::Hold, None);
    let front = Some((1.0, 0.0));
    let scenario = crate::test_builders::scenario(ArenaMap::flat(120, 50), vec![]);
    let leader = &mut b.units_mut_for_test()[0];
    let here = leader.nav.position;
    let off = |x: f64, y: f64| Point {
        x: here.x + x,
        y: here.y + y,
    };
    let mut heading = |threat: Point, goal: Option<Point>| {
        leader.perception = Default::default();
        leader.perception.remember_for_test(threat, 0);
        leader.nav.goal = goal;
        compute_heading(leader, &scenario, front).unwrap()
    };
    assert_eq!(heading(off(40.0, 20.0), None), (1.0, 0.0), "a new contact");
    assert_eq!(
        heading(off(40.0, 0.0), Some(off(0.0, 5.0))),
        (1.0, 0.0),
        "the leader shifts to cover beside him"
    );
    assert_eq!(heading(off(0.0, 40.0), None), (0.0, 1.0), "a flank threat");
    assert_eq!(
        heading(off(40.0, 0.0), Some(off(0.0, 40.0))),
        (0.0, 1.0),
        "the squad marches off"
    );
}
