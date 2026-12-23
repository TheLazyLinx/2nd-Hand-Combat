//! A gun with an area order answers men firing on its crew from the side and then goes back to its
//! area, and does not go on firing for ever where nobody has been seen (ADR 0022 §6).

use super::super::tests::{crew_unit, mg_scenario};
use crate::{definitions::STEP, types::*, Battle};

const GUN: Point = Point { x: 40.5, y: 100.5 };
const AREA: Point = Point { x: 140.5, y: 100.5 };
/// Behind the wall.
const HIDDEN: Point = Point { x: 220.5, y: 90.5 };

/// An MG 08 facing east and ordered to fire on `AREA`, with a Frenchman at `enemy` and another at `HIDDEN`. A wall 60 m
/// beyond the area hides whatever stands behind it.
fn battle(enemy: Point) -> Battle {
    let mut map = ArenaMap::flat(240, 200);
    map.obstacles.push(Obstacle {
        x: 200,
        y: 0,
        width: 1,
        height: 200,
        height_metres: 4.0,
    });
    let crew = |id, x, y| crew_unit(id, 0, "de-mg-crew-1914", Point { x, y }, Some(1), vec![]);
    let mut units = vec![crew(1, GUN.x, GUN.y), crew(2, GUN.x - 0.9, GUN.y + 0.8)];
    // The second one, always hidden, keeps the battle going if the first falls.
    for (id, at) in [(10, enemy), (11, HIDDEN)] {
        units.push(crew_unit(id, 1, "fr-infantry-1914", at, None, vec![]));
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG 08 Team".into(),
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        ..Default::default()
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: GUN,
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 5000,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let officer = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: None,
        allow_all_seeing_viewer: true,
    });
    let mut sc = mg_scenario(map, 5, units, groups, mounts, officer);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut b = Battle::new(sc).expect("the battle starts");
    fire_on_area(&mut b);
    b
}

fn fire_on_area(b: &mut Battle) {
    let (center, radius) = (AREA, 8.0);
    b.mounts_mut_for_test()[0].beaten_zone_order = Some((center, radius));
}

/// Rounds the gun fires in the next `seconds`.
fn rounds(b: &mut Battle, seconds: f64) -> u32 {
    let before = b.mounts_for_test()[0].shots_fired;
    for _ in 0..(seconds / STEP) as u32 {
        b.step();
    }
    b.mounts_for_test()[0].shots_fired - before
}

#[test]
fn a_gun_stops_firing_on_an_area_where_nobody_is_seen() {
    let mut b = battle(Point { y: 80.5, ..HIDDEN });
    assert!(rounds(&mut b, 60.0) > 100, "it fires on the area at once");
    rounds(&mut b, 60.0);
    assert_eq!(rounds(&mut b, 30.0), 0, "it goes on firing at nothing");
}

#[test]
fn a_quiet_gun_fires_on_its_area_again_when_an_enemy_appears_there() {
    let mut b = battle(Point { y: 80.5, ..HIDDEN });
    rounds(&mut b, 150.0);
    b.units_mut_for_test()[2].nav.position = Point {
        x: AREA.x,
        y: AREA.y + 12.0,
    };
    assert!(rounds(&mut b, 15.0) > 0);
}

#[test]
fn a_gun_turns_to_answer_men_firing_on_its_crew_and_then_returns_to_its_area() {
    // South of the gun, a quarter turn from its area.
    let mut b = battle(Point {
        x: GUN.x,
        y: GUN.y + 60.0,
    });
    let faces = |b: &Battle| b.mounts_for_test()[0].facing_rad;
    let mut turned = false;
    for _ in 0..(40.0 / STEP) as u32 {
        b.step();
        turned |= faces(&b) > 1.0;
    }
    assert!(turned, "the gun never turned on the man firing at its crew");
    b.units_mut_for_test()[2].nav.position = Point { y: 80.5, ..HIDDEN };
    assert!(rounds(&mut b, 40.0) > 0);
    assert!(faces(&b).abs() < 0.5, "it does not go back to its area");
}

#[test]
fn an_order_that_repeats_the_last_starts_a_quiet_gun_again() {
    let mut b = battle(Point { y: 80.5, ..HIDDEN });
    rounds(&mut b, 150.0);
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 1 },
        payload: OrderPayload::FireOnBeatenZone {
            center: AREA,
            radius: 8.0,
        },
        plan: None,
    })
    .unwrap();
    assert!(rounds(&mut b, 20.0) > 0);
}
