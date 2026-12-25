//! How a battery corrects its fire from where its rounds are seen to burst (ADR 0034).
use super::*;
use crate::{artillery::schedule, terrain::TerrainCache, test_builders::hold_soldier, unit::Unit};

const ENEMY: Point = Point { x: 130.5, y: 20.5 };
/// The one man who saw him judges him 24 m too near.
const JUDGED: Point = Point { x: 106.5, y: 20.5 };

/// Where a battery lays six rounds at an enemy its observer misjudges.
fn aims(wall: bool, requested: bool) -> Vec<Point> {
    aims_near(118.5, wall, requested)
}

fn aims_near(target_x: f64, wall: bool, requested: bool) -> Vec<Point> {
    let mut map = ArenaMap::flat(200, 40);
    if wall {
        map.obstacles.push(Obstacle {
            x: 40,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 6.,
        });
    }
    map.battlefield = Some(Battlefield {
        rooms: vec![],
        batteries: vec![Battery {
            gun: "canon-75".into(),
            rounds: 6,
            start_seconds: 1,
            interval_seconds: 1,
            target: Point {
                x: target_x,
                y: 20.5,
            },
            requested,
            ..Default::default()
        }],
    });
    let cache = TerrainCache::new(&map);
    let man = |id, faction, at| Unit::new(hold_soldier(id, faction, "infantry", at, None));
    let mut units = vec![man(1, 0, Point { x: 20.5, y: 20.5 }), man(2, 1, ENEMY)];
    let body = units[1].body();
    let (mut rng, mut out, mut laid) = (7, vec![], vec![]);
    for tick in (20..=120).step_by(20) {
        let seen = &mut units[0].perception;
        seen.update_observations(tick, &[(2, 1, ENEMY, body, tick)]);
        seen.judge(2, tick, JUDGED);
        laid.push(
            aim_point(
                &map.battlefield.as_ref().unwrap().batteries[0],
                &units,
                tick,
            )
            .unwrap(),
        );
        schedule(&mut map, &cache, &units, tick, &mut rng, &mut out);
        assert_eq!(out.len(), 1);
    }
    laid
}

#[test]
fn a_battery_corrects_its_fire_from_the_bursts_its_men_see() {
    let laid = aims(false, false);
    assert_eq!(laid[0], JUDGED);
    // What is left is the scatter of the round he corrected from and his error in the gap.
    for at in &laid[2..] {
        assert!(at.distance(ENEMY) < 9., "laid at {at:?}");
    }
}

#[test]
fn rounds_lost_in_dead_ground_are_walked_out_to_the_enemy() {
    let laid = aims(true, false);
    assert_eq!(laid[0], JUDGED);
    assert!((laid[1].x - JUDGED.x - LOST_ROUND_STEP_M).abs() < 1e-9);
    // Never a sight of a burst, so it stays within a step and the scatter of a round.
    for at in &laid[1..] {
        assert!(
            at.distance(ENEMY) < LOST_ROUND_STEP_M + 5.,
            "laid at {at:?}"
        );
    }
}

/// He stands 38 m from the target: a step on from a round that was nearly right leaves the area.
#[test]
fn a_battery_that_cannot_step_further_keeps_its_range() {
    let laid = aims_near(92.5, true, false);
    assert_eq!(laid.len(), 6);
    assert!((laid[1].x - JUDGED.x - LOST_ROUND_STEP_M).abs() < 1e-9);
    assert_eq!(laid[2], laid[1]);
}

#[test]
fn an_officers_request_stays_where_he_points() {
    assert!(aims(false, true)
        .iter()
        .all(|at| at.x == 118.5 && at.y == 20.5));
}
