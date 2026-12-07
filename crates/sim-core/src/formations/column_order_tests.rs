//! Column file order (Sprint G BAL-3): every man keeps the file he stands in whichever way the
//! column faces, so a column laid with its files "the other way round" no longer swaps files as
//! it moves off, and a single file splits into two files alternately.

use super::tests::make_squad_scenario;
use super::*;
use crate::Battle;

const EAST: (f64, f64) = (1.0, 0.0);
const WEST: (f64, f64) = (-1.0, 0.0);

/// The file each follower gets (0 = left, 1 = right of the heading), by unit index.
fn files(heading: (f64, f64), leader: Point, followers: &[Point]) -> Vec<usize> {
    let mut order: Vec<(f64, usize)> = (0..followers.len()).map(|i| (0.0, i)).collect();
    slots::order_followers(Formation::Column, heading, leader, &mut order, |i| {
        followers[i]
    });
    let mut file = vec![0; followers.len()];
    for (rank, &(_, i)) in order.iter().enumerate() {
        file[i] = rank % 2;
    }
    file
}

/// A road column behind its leader on the north file (y = 30), laid north, south per rank and
/// numbered from the front: followers south 0, north 1, south 1, north 2.
fn road_column(dir_x: f64) -> (Point, Vec<Point>) {
    let at = |rank: f64, y: f64| Point {
        x: 50.0 - dir_x * 2.0 * rank,
        y,
    };
    let leader = at(0.0, 30.0);
    let followers = vec![at(0.0, 32.0), at(1.0, 30.0), at(1.0, 32.0), at(2.0, 30.0)];
    (leader, followers)
}

#[test]
fn every_man_keeps_the_file_he_stands_in_whichever_way_the_column_faces() {
    // Facing east the left file is north (smaller y); facing west it is south.
    let (leader, followers) = road_column(1.0);
    assert_eq!(files(EAST, leader, &followers), vec![1, 0, 1, 0]);
    let (leader, followers) = road_column(-1.0);
    assert_eq!(files(WEST, leader, &followers), vec![0, 1, 0, 1]);
}

#[test]
fn a_single_file_splits_into_two_files_alternately_front_to_back() {
    let leader = Point { x: 50.0, y: 30.0 };
    let followers: Vec<Point> = (1..=5)
        .map(|k| Point {
            x: 50.0 - 2.0 * f64::from(k),
            y: 30.0,
        })
        .collect();
    assert_eq!(files(EAST, leader, &followers), vec![0, 1, 0, 1, 0]);
}

/// The side of the column's axis (y = 30.5) a man stands on.
fn north(p: Point) -> bool {
    p.y < 30.5
}

#[test]
fn a_column_laid_the_other_way_round_marches_off_without_swapping_files() {
    let mut map = ArenaMap::flat(180, 60);
    map.patrol = vec![Point { x: 150.5, y: 30.5 }];
    // A tall wall hides the distant enemy so the squad marches without contact.
    map.obstacles.push(Obstacle {
        x: 165,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    // The leader heads the column between its files; his followers are numbered south, north,
    // south, north, so in member order each would take the other file.
    let at = |x: f64, y: f64| Point { x, y };
    let f0 = vec![
        (1, at(31.5, 30.5)),
        (2, at(29.5, 31.5)),
        (3, at(27.5, 29.5)),
        (4, at(27.5, 31.5)),
        (5, at(25.5, 29.5)),
    ];
    let sc = make_squad_scenario(
        map,
        3,
        DoctrineOverrides {
            formation: Some(Formation::Column),
            route_preference: Some(RoutePreference::Fastest),
            ..Default::default()
        },
        &f0,
        &[(10, Point { x: 175.5, y: 30.5 })],
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    let start: Vec<(u32, bool)> = f0[1..].iter().map(|&(id, p)| (id, north(p))).collect();
    let mut battle = Battle::new(sc).unwrap();
    for _ in 0..300 {
        battle.step();
        let snap = battle.snapshot();
        for &(id, was_north) in &start {
            let p = snap.units.iter().find(|u| u.id == id).unwrap().position;
            assert_eq!(
                north(p),
                was_north,
                "follower {id} crossed the column's axis at tick {} (at {p:?})",
                battle.tick()
            );
        }
    }
    let leader = battle.snapshot().units[0].position;
    assert!(
        leader.x > 45.0,
        "the column marched off (leader at {leader:?})"
    );
}
