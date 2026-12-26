//! The player's officer may lead one of the squads himself, above all once command has passed to a
//! squad leader. He carries out what that squad is ordered to do, at its head.

use super::*;
use crate::{battle::Battle, test_builders::hold_soldier as soldier};

pub(super) fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub(super) fn group(id: u32, parent: Option<u32>, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Squad {id}"),
        faction: 0,
        parent,
        leader: Some(leader),
        doctrine: DoctrineOverrides {
            formation: Some(Formation::SkirmishLine),
            ..Default::default()
        },
        standing_plan: None,
    }
}

pub(super) fn men(ids: std::ops::Range<u32>, group: u32, x: f64) -> Vec<UnitPlacement> {
    ids.enumerate()
        .map(|(i, id)| {
            let at = p(x, 20.5 + 3.0 * i as f64);
            UnitPlacement {
                doctrine: DoctrineOverrides::default(),
                ..soldier(id, 0, "fr-infantry-1914", at, Some(group))
            }
        })
        .collect()
}

/// Soldier 1 is the player's commander; the one enemy is far away and out of sight.
pub(super) fn battle(groups: Vec<GroupDefinition>, mut units: Vec<UnitPlacement>) -> Battle {
    units.push(soldier(99, 1, "de-officer-1914", p(230.5, 2.5), None));
    let mut map = ArenaMap::flat(240, 60);
    map.obstacles.push(Obstacle {
        x: 222,
        y: 0,
        width: 1,
        height: 10,
        height_metres: 3.0,
    });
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

/// Squad 10, led by the commander.
fn own_squad() -> Battle {
    battle(vec![group(10, None, 1)], men(1..5, 10, 20.5))
}

fn send(b: &mut Battle, target: OrderTarget, payload: OrderPayload) {
    b.queue_order(OrderInput {
        target,
        payload,
        plan: None,
    })
    .expect("order accepted");
}

fn march(b: &mut Battle, group_id: u32, x: f64) {
    let destination = p(x, 25.5);
    let route = None;
    let payload = OrderPayload::MoveAdvance { destination, route };
    send(b, OrderTarget::Group { group_id }, payload);
}

pub(super) fn run(b: &mut Battle, seconds: u32) {
    for _ in 0..seconds * 20 {
        b.step();
    }
}

pub(super) fn at(b: &Battle, id: u32) -> Point {
    let units = b.units_for_test();
    units[units.iter().position(|u| u.placement.id == id).unwrap()]
        .nav
        .position
}

#[test]
fn the_commander_leads_his_own_squad_where_it_is_ordered() {
    let mut b = own_squad();
    march(&mut b, 10, 60.5);
    run(&mut b, 60);
    for id in 1..5 {
        let distance = at(&b, id).distance(p(60.5, 25.5));
        assert!(distance < 15.0, "soldier {id} is {distance:.0} m away");
    }
}

#[test]
fn the_latest_word_counts_whether_to_the_squad_or_to_himself() {
    let mut b = own_squad();
    let me = OrderTarget::CommanderSelf;
    let stay = OrderPayload::Hold { position: None };
    send(&mut b, me, stay);
    march(&mut b, 10, 60.5);
    run(&mut b, 12);
    let on_the_way = at(&b, 1).x;
    assert!(on_the_way > 25.0, "{on_the_way}");
    send(&mut b, me, stay);
    run(&mut b, 12);
    assert!(at(&b, 1).x - on_the_way < 1.0, "{:?}", at(&b, 1));
}

#[test]
fn an_officer_with_squads_under_him_is_not_marched_off_with_them() {
    let mut units = men(1..2, 10, 10.5);
    units[0].doctrine.mission = Some(Mission::Hold);
    units.extend(men(2..5, 11, 20.5));
    let mut b = battle(vec![group(10, None, 1), group(11, Some(10), 2)], units);
    march(&mut b, 10, 60.5);
    run(&mut b, 40);
    assert!(at(&b, 2).x > 40.0, "{:?}", at(&b, 2));
    assert!(at(&b, 1).x < 12.0, "{:?}", at(&b, 1));
}

#[test]
fn the_tail_of_a_marching_squad_out_of_earshot_keeps_up_on_an_order() {
    let mut long = group(10, None, 1);
    long.doctrine.formation = Some(Formation::Column);
    long.doctrine.formation_spacing = Some(4.0);
    long.doctrine.initiative = Some(Initiative::Low);
    let mut units = men(1..19, 10, 75.5);
    for (i, man) in units.iter_mut().enumerate() {
        man.position = p(75.5 - 4.0 * i as f64, 25.5);
    }
    let mut b = battle(vec![long], units);
    march(&mut b, 10, 145.5);
    run(&mut b, 100);
    let tail = at(&b, 18);
    let leader = at(&b, 1);
    assert!(leader.x > 140.0, "{leader:?}");
    assert!(tail.distance(leader) > 31.0, "within earshot: {tail:?}");
    assert!(tail.x > 60.0, "left behind at {tail:?}");
}
