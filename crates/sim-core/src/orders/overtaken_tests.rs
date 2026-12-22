//! Orders that arrive out of turn (ADR 0021 §5, amendment): whatever the order of arrival, the
//! squads end up as if every order had come in the order it was issued.

use super::*;
use crate::{battle::Battle, test_builders::hold_soldier as soldier};

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn group(id: u32, parent: Option<u32>, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Squad {id}"),
        faction: 0,
        parent,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

/// Officer 1 and his squads on a map `width` m long; a wall hides the one enemy.
fn battle(width: u32, groups: Vec<GroupDefinition>, mut units: Vec<UnitPlacement>) -> Battle {
    let mut map = ArenaMap::flat(width, 60);
    map.obstacles.push(Obstacle {
        x: width - 10,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    units.push(soldier(1, 0, "fr-officer-1914", p(10.5, 30.5), None));
    units.push(soldier(
        99,
        1,
        "de-infantry-1914",
        p(f64::from(width) - 4.5, 30.5),
        None,
    ));
    Battle::new(Scenario {
        seed: 3,
        groups,
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: true,
        }),
        ..crate::test_builders::scenario(map, units)
    })
    .expect("valid scenario")
}

const HOLD: OrderPayload = OrderPayload::Hold { position: None };

fn march(x: f64) -> OrderPayload {
    OrderPayload::MoveAdvance {
        destination: p(x, 30.5),
        route: None,
    }
}

fn step(payload: OrderPayload) -> OrderStep {
    OrderStep {
        payload,
        advance_when: StepCompletion::AfterSeconds { seconds: 600.0 },
    }
}

fn plan(steps: Vec<OrderStep>) -> Option<OrderPlan> {
    Some(OrderPlan {
        steps,
        contingencies: vec![],
    })
}

fn send(b: &mut Battle, group_id: u32, payload: OrderPayload, plan: Option<OrderPlan>) -> u32 {
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id },
        payload,
        plan,
    })
    .expect("order accepted")
}

fn run(b: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP).round() as u32 {
        b.step();
    }
}

fn maneuver(b: &mut Battle, group_id: u32) -> Option<OrderPayload> {
    b.orders_mut_for_test()
        .group_orders
        .iter()
        .find(|g| g.group_id == group_id)
        .and_then(|g| g.maneuver)
}

fn on_their_way(b: &mut Battle) -> usize {
    b.orders_mut_for_test().in_transit.len()
}

#[test]
fn a_plan_sent_by_runner_does_not_replace_the_hold_whistled_after_it() {
    let mut b = battle(
        140,
        vec![group(10, None, 2)],
        vec![soldier(2, 0, "fr-infantry-1914", p(45.5, 30.5), Some(10))],
    );
    send(
        &mut b,
        10,
        march(90.5),
        plan(vec![step(march(90.5)), step(HOLD)]),
    );
    run(&mut b, 3.0);
    send(&mut b, 10, HOLD, None);
    run(&mut b, 3.0);
    assert_eq!(
        maneuver(&mut b, 10),
        Some(HOLD),
        "the whistle arrives first"
    );
    assert_eq!(on_their_way(&mut b), 1, "the runner is still on his way");
    run(&mut b, 20.0);
    assert_eq!(on_their_way(&mut b), 0);
    assert_eq!(maneuver(&mut b, 10), Some(HOLD));
    for viewer in [Viewer::AllSeeing, Viewer::Commander { unit_id: 1 }] {
        let shown = b.officer_snapshot_for_viewer(&viewer).unwrap();
        assert_eq!(shown.active_group_orders[0].maneuver, Some(HOLD));
        assert_eq!(shown.active_group_orders[0].total_steps, 1);
    }
}

#[test]
fn a_cancel_stops_the_order_it_overtakes() {
    let ids = 10..15u32;
    let mut b = battle(
        140,
        ids.clone().map(|g| group(g, None, g - 8)).collect(),
        ids.clone()
            .map(|g| {
                let at = p(85.5, 10.5 + 8.0 * f64::from(g - 10));
                soldier(g - 8, 0, "fr-infantry-1914", at, Some(g))
            })
            .collect(),
    );
    for g in ids {
        send(&mut b, g, march(120.5), None);
    }
    send(&mut b, 14, OrderPayload::CancelOrder, None);
    b.step();
    // The overload of five squads slows the order, not the cancel.
    let arrives: Vec<u32> = b
        .orders_mut_for_test()
        .in_transit
        .iter()
        .filter(|t| t.order.target == OrderTarget::Group { group_id: 14 })
        .map(|t| t.deliver_tick)
        .collect();
    assert!(arrives[1] < arrives[0], "{arrives:?}");
    run(&mut b, 60.0);
    assert_eq!(on_their_way(&mut b), 0);
    assert_eq!(maneuver(&mut b, 13), Some(march(120.5)));
    assert_eq!(maneuver(&mut b, 14), None);
}

/// What the squads were left with: every group's manoeuvre, zone and plan length, as it is and as
/// the commander knows it, and every soldier's zone, own order and fire discipline.
fn outcome(b: &mut Battle) -> String {
    let snap = b.snapshot();
    let formations: Vec<_> = snap
        .groups
        .iter()
        .map(|g| (g.group_id, g.formation))
        .collect();
    let mut shown = b
        .officer_snapshot_for_viewer(&Viewer::Commander { unit_id: 1 })
        .unwrap()
        .active_group_orders;
    shown.retain(|g| g.maneuver.is_some() || g.beaten_zone.is_some());
    let shown: Vec<_> = shown
        .iter()
        .map(|g| (g.group_id, g.maneuver, g.beaten_zone, g.total_steps))
        .collect();
    let orders = b.orders_mut_for_test();
    let mut real: Vec<_> = orders
        .group_orders
        .iter()
        .filter(|g| g.maneuver.is_some() || g.beaten_zone.is_some())
        .map(|g| (g.group_id, g.maneuver, g.beaten_zone, g.steps.len()))
        .collect();
    real.sort_by_key(|g| g.0);
    let own: Vec<_> = orders
        .unit_overrides
        .iter()
        .map(|o| o.map(|o| o.payload))
        .collect();
    let men: Vec<_> = b
        .units_for_test()
        .iter()
        .map(|u| (u.combat.beaten_zone_order, u.doctrine.fire_discipline))
        .collect();
    format!("{real:?}\nshown {shown:?}\nown {own:?}\nmen {men:?}\n{formations:?}")
}

/// Issues `orders` at once and lets them arrive one a tick in the sequence `arrival`.
fn arriving(orders: &[&(OrderTarget, OrderPayload, Option<OrderPlan>)], arrival: &[u32]) -> String {
    // Section 10 (leader 2) with squad 11 (leader 3) under it, all in the officer's voice.
    let mut b = battle(
        64,
        vec![group(10, None, 2), group(11, Some(10), 3)],
        vec![
            soldier(2, 0, "fr-infantry-1914", p(20.5, 30.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(20.5, 34.5), Some(11)),
            soldier(4, 0, "fr-infantry-1914", p(20.5, 36.5), Some(11)),
        ],
    );
    for &(target, payload, plan) in orders {
        b.queue_order(OrderInput {
            target: *target,
            payload: *payload,
            plan: plan.clone(),
        })
        .expect("order accepted");
    }
    b.step();
    let now = b.tick();
    let in_transit = &mut b.orders_mut_for_test().in_transit;
    assert_eq!(in_transit.len(), orders.len());
    for (item, place) in in_transit.iter_mut().zip(arrival) {
        item.deliver_tick = now + 1 + place;
    }
    for _ in 0..=orders.len() {
        b.step();
    }
    assert_eq!(on_their_way(&mut b), 0);
    outcome(&mut b)
}

#[test]
fn squads_end_up_the_same_whatever_order_their_orders_arrive_in() {
    let section = OrderTarget::Group { group_id: 10 };
    let squad = OrderTarget::Group { group_id: 11 };
    let voice = OrderTarget::NearbyVoice { radius_m: 30.0 };
    let zone = |y| OrderPayload::FireOnBeatenZone {
        center: p(45.5, y),
        radius: 5.0,
    };
    let volley = |discipline| OrderPayload::SetFireDiscipline { discipline };
    let line = OrderPayload::SetFormation {
        formation: Formation::Line,
    };
    let cancel = OrderPayload::CancelOrder;
    let kinds = [
        (section, march(40.5), None),
        (section, HOLD, plan(vec![step(HOLD), step(march(30.5))])),
        (section, zone(10.5), None),
        (section, volley(FireDiscipline::HoldFire), None),
        (section, cancel, None),
        (squad, HOLD, None),
        (squad, zone(20.5), None),
        (squad, line, None),
        (squad, cancel, None),
        (voice, march(35.5), None),
        (voice, zone(50.5), None),
        (voice, cancel, None),
    ];
    // Every pair, and a third order after each, in the sequences the pairs do not cover.
    let check = |i: usize| {
        let a = &kinds[i];
        for (j, b) in kinds.iter().enumerate() {
            let in_turn = arriving(&[a, b], &[0, 1]);
            assert_eq!(in_turn, arriving(&[a, b], &[1, 0]), "{i} then {j}");
            let c = &kinds[(i + 2 * j + 1) % kinds.len()];
            let in_turn = arriving(&[a, b, c], &[0, 1, 2]);
            for arrival in [[2, 1, 0], [1, 2, 0], [2, 0, 1]] {
                let out = arriving(&[a, b, c], &arrival);
                assert_eq!(in_turn, out, "{i}, {j}, then {c:?} arriving {arrival:?}");
            }
        }
    };
    std::thread::scope(|s| {
        for i in 0..kinds.len() {
            let check = &check;
            s.spawn(move || check(i));
        }
    });
}
