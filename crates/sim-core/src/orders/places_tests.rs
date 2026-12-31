//! A platoon ordered to one spot arrives side by side, and its plan goes on once most of its squads
//! are there.

use super::own_squad_tests::{at, battle, group, men, p, run};
use super::*;
use crate::battle::Battle;

/// Officer 1 on Hold, who stays behind, and three squads of six 20 m apart, led by 10, 20 and 30.
fn platoon(third_squad_y: f64) -> Battle {
    let mut units = men(1..2, 10, 10.5);
    units[0].doctrine.mission = Some(Mission::Hold);
    for (squad, y) in [(1, 5.5), (2, 25.5), (3, third_squad_y)] {
        for (i, mut man) in men(squad * 10..squad * 10 + 6, 10 + squad, 20.5)
            .into_iter()
            .enumerate()
        {
            man.position.y = y + 2.0 * i as f64;
            units.push(man);
        }
    }
    let squad = |n: u32| group(10 + n, Some(10), n * 10);
    battle(
        vec![group(10, None, 1), squad(1), squad(2), squad(3)],
        units,
    )
}

fn advance(x: f64) -> OrderStep {
    OrderStep {
        payload: OrderPayload::MoveAdvance {
            destination: p(x, 25.5),
            route: None,
        },
        advance_when: StepCompletion::OnArrival { radius_m: 5.0 },
    }
}

fn order(b: &mut Battle, steps: Vec<OrderStep>) {
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: steps[0].payload,
        plan: (steps.len() > 1).then_some(OrderPlan {
            steps,
            contingencies: vec![],
        }),
    })
    .expect("order accepted");
}

#[test]
fn squads_of_a_platoon_keep_their_places_beside_each_other() {
    let mut b = platoon(45.5);
    order(&mut b, vec![advance(70.5)]);
    run(&mut b, 70);
    for (leader, y) in [(10, 5.5), (20, 25.5), (30, 45.5)] {
        let distance = at(&b, leader).distance(p(70.5, y));
        assert!(distance < 3.0, "leader {leader} is {distance:.0} m off");
    }
}

#[test]
fn a_platoon_goes_on_with_its_plan_while_its_officer_stays_behind() {
    let mut b = platoon(45.5);
    order(&mut b, vec![advance(45.5), advance(70.5)]);
    run(&mut b, 80);
    assert!(at(&b, 1).x < 12.0);
    assert!(at(&b, 20).x > 65.0, "{:?}", at(&b, 20));
}

#[test]
fn a_squad_that_cannot_get_there_does_not_hold_up_the_platoon() {
    let mut b = platoon(45.5);
    order(&mut b, vec![advance(45.5), advance(70.5)]);
    // The first squad is told to stay where it is.
    let stay = OrderPayload::Hold { position: None };
    run(&mut b, 8);
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 11 },
        payload: stay,
        plan: None,
    })
    .expect("order accepted");
    run(&mut b, 80);
    assert!(at(&b, 10).x < 40.0, "{:?}", at(&b, 10));
    assert!(at(&b, 20).x > 65.0, "{:?}", at(&b, 20));
}

#[test]
fn a_squad_far_from_the_others_is_drawn_in_and_does_not_shift_them() {
    let scenario = |far: f64| {
        let mut units = Vec::new();
        for (squad, y) in [(1, 20.0), (2, 40.0), (3, 60.0), (4, far)] {
            units.extend(men(squad..squad + 1, 10 + squad, y));
        }
        let groups = (11..15).map(|id| group(id, Some(10), id - 10));
        Scenario {
            groups: std::iter::once(group(10, None, 0)).chain(groups).collect(),
            ..crate::test_builders::scenario(ArenaMap::flat(300, 60), units)
        }
    };
    let offsets = |far: f64| {
        let s = scenario(far);
        let units: Vec<Unit> = s.units.iter().cloned().map(Unit::new).collect();
        let places = places::of(&s, &units, 10, &(10..15).collect());
        let zero = OrderPayload::Hold {
            position: Some(p(0.0, 0.0)),
        };
        (11..15)
            .map(|g| match places::for_squad(&places, Some(g), zero) {
                OrderPayload::Hold { position: Some(at) } => at.x,
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(offsets(80.0), [-30.0, -10.0, 10.0, 30.0]);
    assert_eq!(offsets(280.0), [-30.0, -10.0, 10.0, 60.0]);
}

/// What the platoon's plan reports of its last step (#310).
fn last_step_done(b: &mut Battle) -> bool {
    let orders = b.orders_mut_for_test();
    let plan = orders.group_orders.iter().find(|g| g.group_id == 10);
    plan.expect("the platoon has a plan")
        .to_snapshot(0)
        .last_step_done
}

#[test]
fn a_plan_reports_its_last_step_done_only_once_the_platoon_is_there() {
    let mut b = platoon(45.5);
    order(&mut b, vec![advance(45.5), advance(70.5)]);
    run(&mut b, 10);
    assert!(!last_step_done(&mut b), "reported done on the way");
    run(&mut b, 70);
    assert!(at(&b, 20).x > 65.0, "{:?}", at(&b, 20));
    assert!(last_step_done(&mut b), "not reported done on arrival");
}
