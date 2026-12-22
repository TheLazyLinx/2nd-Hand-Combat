//! A new leader carries on to his predecessor's waypoint (`succession`), whichever way the squad
//! patrols; Loose soldiers keep their own.

use super::super::tests::make_squad_scenario;
use crate::{definitions::STEP, types::*, Battle};

/// Waypoints west, centre and east; the squad starts at the centre with the enemy walled off.
fn squad(ids: [u32; 4], formation: Formation) -> Battle {
    let mut map = ArenaMap::flat(200, 50);
    map.patrol = [10.5, 90.5, 170.5].map(|x| Point { x, y: 25.5 }).to_vec();
    map.obstacles.push(Obstacle {
        x: 190,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let men: Vec<(u32, Point)> = ids
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            (
                id,
                Point {
                    x: 90.5,
                    y: 22.5 + 2.0 * i as f64,
                },
            )
        })
        .collect();
    let sc = make_squad_scenario(
        map,
        3,
        DoctrineOverrides {
            formation: Some(formation),
            ..Default::default()
        },
        &men,
        &[(100, Point { x: 195.5, y: 25.5 })],
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    Battle::new(sc).unwrap()
}

fn run(b: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP).round() as u32 {
        b.step();
    }
}

fn x_of(b: &Battle, id: u32) -> f64 {
    let units = b.units_for_test();
    units
        .iter()
        .find(|u| u.placement.id == id)
        .unwrap()
        .nav
        .position
        .x
}

/// Runs a squad led by `ids[0]`, kills him after 10 s, and returns how far the next man, `ids[1]`,
/// goes along x in the 25 s after.
fn successor_travel(ids: [u32; 4], formation: Formation) -> f64 {
    let mut b = squad(ids, formation);
    run(&mut b, 10.0);
    let leader = ids[0];
    let units = b.units_mut_for_test();
    units
        .iter_mut()
        .find(|u| u.placement.id == leader)
        .unwrap()
        .vitals
        .hp = 0.0;
    let from = x_of(&b, ids[1]);
    run(&mut b, 25.0);
    x_of(&b, ids[1]) - from
}

#[test]
fn a_new_leader_keeps_the_squad_on_its_way() {
    // The leader makes for the east waypoint (2 % 3); the next man's own is the west one (3 % 3).
    let east = successor_travel([2, 3, 6, 9], Formation::SkirmishLine);
    assert!(east > 10.0, "the squad should go on east, went {east:.1} m");
    // The other way round: from west (3 % 3) with an eastward successor (5 % 3).
    let west = successor_travel([3, 5, 8, 11], Formation::SkirmishLine);
    assert!(
        west < -10.0,
        "the squad should go on west, went {west:.1} m"
    );
}

#[test]
fn loose_soldiers_keep_their_own_waypoints() {
    let travel = successor_travel([2, 3, 6, 9], Formation::Loose);
    assert!(
        travel < -10.0,
        "he patrols west for himself, went {travel:.1} m"
    );
}
