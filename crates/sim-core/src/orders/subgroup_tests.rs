//! Orders to a section reach the squads under it: they replace what a squad was told before, and
//! wake its shaken men (#131, #143). A squad whose leader has broken still reports (#135).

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

fn battle(groups: Vec<GroupDefinition>, units: Vec<UnitPlacement>) -> Battle {
    Battle::new(Scenario {
        seed: 3,
        groups,
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: true,
        }),
        ..crate::test_builders::scenario(ArenaMap::flat(240, 60), units)
    })
    .expect("valid scenario")
}

/// Officer 1, section 10 (soldier 2) and squad 11 under it (soldiers 3 and 4), all close by.
fn section() -> Battle {
    battle(
        vec![group(10, None, 2), group(11, Some(10), 3)],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 30.5), None),
            soldier(2, 0, "fr-infantry-1914", p(20.5, 30.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(20.5, 34.5), Some(11)),
            soldier(4, 0, "fr-infantry-1914", p(20.5, 36.5), Some(11)),
            soldier(99, 1, "de-officer-1914", p(230.5, 5.5), None),
        ],
    )
}

fn send(b: &mut Battle, group_id: u32, payload: OrderPayload) {
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id },
        payload,
        plan: None,
    })
    .expect("order accepted");
}

const MARCH: OrderPayload = OrderPayload::MoveAdvance {
    destination: Point { x: 60.5, y: 30.5 },
    route: None,
};

#[test]
fn a_new_order_to_the_section_moves_a_squad_told_to_hold_before() {
    let mut b = section();
    send(&mut b, 11, OrderPayload::Hold { position: None });
    for _ in 0..60 {
        b.step();
    }
    send(&mut b, 10, MARCH);
    for _ in 0..200 {
        b.step();
    }
    let squad = &b.units_for_test()[2];
    assert_eq!(squad.placement.id, 3);
    assert!(squad.nav.position.x > 25.0, "{:?}", squad.nav.position);
}

#[test]
fn a_shaken_man_in_a_squad_under_the_section_wakes_when_his_hesitation_ends() {
    let mut b = section();
    send(&mut b, 10, MARCH);
    while b.orders_mut_for_test().group_orders.is_empty() {
        b.step();
    }
    let delivered = b.orders_mut_for_test().group_orders[0].delivered_tick;
    let ends = delivered + (transport::SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32;
    let scenario = Scenario {
        groups: vec![group(10, None, 2), group(11, Some(10), 3)],
        ..crate::test_builders::scenario(ArenaMap::flat(240, 60), vec![])
    };
    let mut units = b.units_for_test().to_vec();
    let mut woken = |tick| {
        units.iter_mut().for_each(|u| u.needs_decision = false);
        b.orders_mut_for_test()
            .wake_finished_hesitations(&scenario, &mut units, tick);
        units
            .iter()
            .filter(|u| u.needs_decision)
            .map(|u| u.placement.id)
            .collect::<Vec<_>>()
    };
    assert!(woken(ends - 1).is_empty());
    assert_eq!(woken(ends), [2, 3, 4]);
}

#[test]
fn a_squad_whose_leader_has_broken_still_reports_its_contacts() {
    // Squad 10 is far out of the officer's sight and voice, with an enemy in view of its men.
    let mut sc_units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 5.5), None),
        soldier(2, 0, "fr-infantry-1914", p(150.5, 40.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(150.5, 42.5), Some(10)),
        soldier(99, 1, "de-officer-1914", p(220.5, 40.5), None),
    ];
    for u in &mut sc_units {
        u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
    }
    let mut b = battle(vec![group(10, None, 2)], sc_units);
    b.identify_for_test(3, 99);
    let mut reported = false;
    for _ in 0..400 {
        let leader = &mut b.units_mut_for_test()[1];
        leader.morale.as_mut().unwrap().band = crate::morale::Band::Broken;
        b.step();
        reported |= b.orders_mut_for_test().intel.contact_on_its_way();
    }
    assert!(b.units_for_test()[1].is_broken());
    assert!(reported);
}
