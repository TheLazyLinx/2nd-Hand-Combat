//! A squad leader stays with his men under fire (`halt`): he stops the squad while his men fall
//! or are pinned, moves on once they are not, and a Close Order squad presses on.

use super::super::tests::make_squad_scenario;
use super::*;
use crate::{definitions::STEP, Battle};

const LEADER: u32 = 1;

/// A 4-man Line squad patrolling east across open ground toward an enemy hidden behind a wall.
fn squad(close_order: bool) -> Battle {
    let mut map = ArenaMap::flat(200, 50);
    map.patrol = vec![Point { x: 180.5, y: 25.5 }];
    map.obstacles.push(Obstacle {
        x: 190,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let f0: Vec<(u32, Point)> = (0..4)
        .map(|i| {
            (
                i + 1,
                Point {
                    x: 20.5,
                    y: 22.5 + 2.0 * f64::from(i),
                },
            )
        })
        .collect();
    let sc = make_squad_scenario(
        map,
        3,
        DoctrineOverrides {
            formation: Some(Formation::Line),
            formation_over_cover: Some(close_order),
            ..Default::default()
        },
        &f0,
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

fn leader(b: &Battle) -> &Unit {
    b.units_for_test()
        .iter()
        .find(|u| u.placement.id == LEADER)
        .unwrap()
}

fn leader_moving(b: &Battle) -> bool {
    leader(b).nav.goal.is_some()
}

fn kill(b: &mut Battle, id: u32) {
    for u in b.units_mut_for_test() {
        if u.placement.id == id {
            u.vitals.hp = 0.0;
        }
    }
}

#[test]
fn a_leader_halts_his_squad_when_one_of_his_men_falls_and_moves_on_after() {
    let mut b = squad(false);
    run(&mut b, 5.0);
    assert!(
        leader_moving(&b),
        "the squad is on the move before anyone falls"
    );
    kill(&mut b, 3);
    run(&mut b, 1.0);
    assert!(!leader_moving(&b), "the leader stops when a man falls");
    let halted_at = leader(&b).nav.position;
    run(&mut b, 5.0);
    assert!(
        leader(&b).nav.position.distance(halted_at) < 0.5,
        "he stays put while the loss is fresh"
    );
    run(&mut b, HALT_AFTER_LOSS_SECONDS - 6.0 + 2.0);
    assert!(
        leader_moving(&b),
        "he moves on once no one has fallen for a while"
    );
}

#[test]
fn a_close_order_leader_presses_on_when_a_man_falls() {
    let mut b = squad(true);
    run(&mut b, 5.0);
    let before = leader(&b).nav.position;
    kill(&mut b, 3);
    run(&mut b, 3.0);
    assert!(leader_moving(&b), "Close Order marches through its losses");
    assert!(leader(&b).nav.position.distance(before) > 2.0);
}

#[test]
fn a_leader_halts_while_a_third_of_his_men_are_pinned() {
    let mut b = squad(false);
    run(&mut b, 5.0);
    assert!(leader_moving(&b));
    // One of his three followers is kept under heavy fire for 3 s.
    for _ in 0..(3.0 / STEP).round() as u32 {
        for u in b.units_mut_for_test() {
            if u.placement.id == 2 {
                u.morale.as_mut().unwrap().suppression = 100.0;
            }
        }
        b.step();
    }
    assert!(!leader_moving(&b), "the leader waits for his pinned man");
    // The fire stops; the man recovers and the squad goes on.
    run(&mut b, 20.0);
    let pinned = b
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == 2)
        .and_then(|u| u.morale.as_ref())
        .is_some_and(|m| m.kind() == MoraleStateKind::Pinned);
    assert!(!pinned, "the follower is no longer pinned");
    assert!(leader_moving(&b), "the leader moves on with him");
}
