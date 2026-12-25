//! Native behaviour tests for corridor-respecting formation slots (ADR 0018 amendment):
//! a Skirmish Line squad marching down a sunken lane stays on its floor,
//! including where the lane is cut across a slope, and still deploys to full width in the open.

use super::tests::make_squad_scenario;
use crate::{types::*, Battle};

const W: u32 = 200;
const H: u32 = 60;
const LANE_Y: f64 = 30.0;
const LANE_FLOOR_HALF_WIDTH: f64 = 2.0;
const LANE_BANK: f64 = 4.0;
const LANE_DEPTH: f64 = 1.8;

/// A flat (or `cross_grade`-sloped, rising southward) map with an optional east-west sunken lane
/// along `LANE_Y`, and a tall wall at the far end hiding the enemy.
fn lane_map(lane: bool, cross_grade: f64) -> ArenaMap {
    let mut m = ArenaMap::flat(W, H);
    for vy in 0..=H {
        let d = (vy as f64 - LANE_Y).abs();
        let cut = if lane && d < LANE_FLOOR_HALF_WIDTH + LANE_BANK {
            LANE_DEPTH * ((LANE_FLOOR_HALF_WIDTH + LANE_BANK - d) / LANE_BANK).min(1.0)
        } else {
            0.0
        };
        for vx in 0..=W {
            m.elevations[(vy * (W + 1) + vx) as usize] = cross_grade * vy as f64 - cut;
        }
    }
    m.patrol = vec![Point { x: 185.5, y: 30.5 }];
    m.obstacles.push(Obstacle {
        x: 192,
        y: 0,
        width: 1,
        height: H,
        height_metres: 4.0,
    });
    m
}

/// Marches a ten-man Skirmish Line squad east from inside the lane for 40 s and returns the
/// followers' largest distance from the lane's centre line over the last 20 s, and how far the
/// leader advanced.
fn march(map: ArenaMap) -> (f64, f64) {
    let squad: Vec<(u32, Point)> = (0..10)
        .map(|k| {
            let x = 20.5 - 2.0 * k as f64;
            (k + 1, Point { x, y: LANE_Y + 0.5 })
        })
        .collect();
    let enemy = [(50, Point { x: 196.5, y: 30.5 })];
    let doctrine = DoctrineOverrides {
        formation: Some(Formation::SkirmishLine),
        ..DoctrineOverrides::default()
    };
    let enemy_doctrine = DoctrineOverrides {
        mission: Some(Mission::Hold),
        ..DoctrineOverrides::default()
    };
    let scenario = make_squad_scenario(map, 7, doctrine, &squad, &enemy, enemy_doctrine);
    let mut battle = Battle::new(scenario).expect("valid lane scenario");
    let mut widest: f64 = 0.0;
    while battle.elapsed() < 40.0 {
        battle.step();
        if battle.elapsed() >= 20.0 {
            let snap = battle.snapshot();
            for u in snap.units.iter().filter(|u| (2..=10).contains(&u.id)) {
                widest = widest.max((u.position.y - LANE_Y).abs());
            }
        }
    }
    let snap = battle.snapshot();
    let leader = snap.units.iter().find(|u| u.id == 1).unwrap();
    (widest, leader.position.x - 20.5)
}

#[test]
fn skirmish_line_closes_into_files_inside_a_sunken_lane() {
    let (widest, advanced) = march(lane_map(true, 0.0));
    assert!(
        advanced > 20.0,
        "squad must keep marching, advanced {advanced:.1} m"
    );
    assert!(
        widest <= LANE_FLOOR_HALF_WIDTH + 1.0,
        "followers must stay in the lane, widest {widest:.1} m from its centre line"
    );
}

#[test]
fn a_lane_cut_across_a_slope_still_holds_the_squad() {
    // The ground rises 0.15 m per metre southward, so the downhill bank stands only about 0.9 m
    // above the leader's feet: the bank test must use the local rise, not his height.
    let (widest, advanced) = march(lane_map(true, 0.15));
    assert!(
        advanced > 20.0,
        "squad must keep marching, advanced {advanced:.1} m"
    );
    assert!(
        widest <= LANE_FLOOR_HALF_WIDTH + 1.0,
        "followers must stay in the lane, widest {widest:.1} m from its centre line"
    );
}

#[test]
fn skirmish_line_still_deploys_to_full_width_on_open_ground() {
    let (widest, advanced) = march(lane_map(false, 0.0));
    assert!(
        advanced > 20.0,
        "squad must keep marching, advanced {advanced:.1} m"
    );
    assert!(
        widest >= 15.0,
        "open-ground Skirmish Line must spread wide, widest {widest:.1} m from the axis"
    );
}

/// The men used to be numbered left to right in the lane as in the open line, so each small step
/// to the side sent somebody to the other end of the file.
#[test]
fn nobody_turns_back_while_the_squad_marches_down_a_lane() {
    let squad: Vec<(u32, Point)> = (0..10)
        .map(|k| {
            let (x, side) = (40.5 - 2.0 * k as f64, if k % 2 == 0 { 0.6 } else { -0.6 });
            (
                k + 1,
                Point {
                    x,
                    y: LANE_Y + side,
                },
            )
        })
        .collect();
    let enemy = [(50, Point { x: 196.5, y: 30.5 })];
    let line = DoctrineOverrides {
        formation: Some(Formation::SkirmishLine),
        ..DoctrineOverrides::default()
    };
    let hold = DoctrineOverrides {
        mission: Some(Mission::Hold),
        ..DoctrineOverrides::default()
    };
    let map = lane_map(true, 0.0);
    let scenario = make_squad_scenario(map, 7, line, &squad, &enemy, hold);
    let mut battle = Battle::new(scenario).expect("valid lane scenario");
    let mut backward = 0.0;
    let mut last: Vec<f64> = squad.iter().map(|(_, p)| p.x).collect();
    while battle.elapsed() < 40.0 {
        battle.step();
        for (x, u) in last.iter_mut().zip(&battle.snapshot().units) {
            backward += (*x - u.position.x).max(0.0);
            *x = u.position.x;
        }
    }
    assert!(
        last[0] > 60.5,
        "the squad marches on, leader at {:.1}",
        last[0]
    );
    assert!(backward < 1.0, "men walked back {backward:.1} m in all");
}
