//! Orders to an emplaced gun and its squad. A gun's facing after its squad is moved: free to turn onto enemies it sees, unlike a gun
//! ordered to a facing, orders too short to pack the gun up for,
//! and orders the crew cannot start at once (ADR 0022 §6–§7).

use super::super::tests::{crew_unit, mg_scenario};
use super::*;
use crate::{
    mounts::{crew, MountRuntime, MountState},
    Battle,
};
use std::f64::consts::FRAC_PI_2;

const START: Point = Point { x: 22.5, y: 30.5 };
const DEST: Point = Point { x: 62.5, y: 30.5 };

/// An MG squad at `START` facing east with its gun's facing locked, and an enemy due south of
/// `DEST` who holds his fire. With `screened`, a wall hides him from `START` but not from `DEST`.
fn scenario(screened: bool) -> Scenario {
    let mut map = ArenaMap::flat(140, 120);
    if screened {
        map.obstacles.push(Obstacle {
            x: 0,
            y: 45,
            width: 55,
            height: 1,
            height_metres: 3.0,
        });
    }
    let at = |x, y| Point { x, y };
    let crew = "de-mg-crew-1914";
    let units = vec![
        crew_unit(1, 0, "de-officer-1914", at(18.5, 30.5), Some(1), vec![]),
        crew_unit(2, 0, crew, START, Some(2), vec![]),
        crew_unit(3, 0, crew, at(21.6, 31.2), Some(2), vec![]),
        crew_unit(20, 1, "fr-officer-1914", at(62.5, 90.5), None, vec![]),
    ];
    let group = |id, parent, leader| GroupDefinition {
        id,
        name: format!("Group {id}"),
        faction: 0,
        parent,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let mount = EmplacedWeaponPlacement {
        id: 7,
        definition_id: "mg-08".into(),
        position: START,
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(2),
        ranged_in: None,
    };
    let officer = OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: true,
    };
    let groups = vec![group(1, None, 1), group(2, Some(1), 2)];
    let mut sc = mg_scenario(map, 19, units, groups, vec![mount], Some(officer));
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    sc.factions[1].doctrine.engagement_distance = Some(5.0);
    sc
}

fn battle(screened: bool) -> Battle {
    start(scenario(screened))
}

fn start(scenario: Scenario) -> Battle {
    let mut battle = Battle::new(scenario).unwrap();
    battle.identify_all_for_test();
    battle.mounts_mut_for_test()[0].locked_facing = true;
    battle.step();
    battle
}

fn order(battle: &mut Battle, payload: OrderPayload) {
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 2 },
            payload,
            plan: None,
        })
        .expect("order queues");
}

fn move_to_dest() -> OrderPayload {
    OrderPayload::MoveAdvance {
        destination: DEST,
        route: None,
    }
}

/// Steps until the gun stands at `DEST`, then long enough for it to turn.
fn run_to_dest(battle: &mut Battle) {
    let arrived = (0..6000).any(|_| {
        battle.step();
        let m = &battle.mounts_for_test()[0];
        m.state.kind() == MountStateKind::Emplaced && m.position.distance(DEST) <= 1.5
    });
    assert!(arrived, "the gun never set up at its destination");
    for _ in 0..300 {
        battle.step();
    }
}

#[test]
fn a_gun_moved_with_its_squad_turns_onto_an_enemy_outside_its_arc() {
    for payload in [
        move_to_dest(),
        OrderPayload::Hold {
            position: Some(DEST),
        },
    ] {
        let mut battle = battle(true);
        order(&mut battle, payload);
        run_to_dest(&mut battle);
        let m = &battle.mounts_for_test()[0];
        assert!(!m.locked_facing);
        assert!(
            crew::angle_diff(m.facing_rad, FRAC_PI_2) < 0.3,
            "{payload:?}: the gun should turn south, faces {:.2}",
            m.facing_rad
        );
        assert!(m.shots_fired > 0, "{payload:?}: the gun never fired");
    }
}

#[test]
fn a_gun_relocated_to_an_ordered_facing_keeps_it() {
    let mut battle = battle(true);
    order(&mut battle, relocate(DEST, 0.0));
    run_to_dest(&mut battle);
    let m = &battle.mounts_for_test()[0];
    assert!(m.locked_facing);
    assert!(crew::angle_diff(m.facing_rad, 0.0) < 0.05);
    assert_eq!(m.shots_fired, 0);
}

#[test]
fn a_gun_ordered_away_while_turning_packs_up_before_turning_onto_a_visible_enemy() {
    let mut battle = battle(false);
    order(&mut battle, move_to_dest());
    // Still turning west when the order arrives, which leaves the enemy outside the arc.
    battle.mounts_mut_for_test()[0].state = MountState::Pivoting {
        target_facing_rad: std::f64::consts::PI,
        ready_tick: 400,
    };
    while battle.tick() < 400 {
        battle.step();
    }
    let m = &battle.mounts_for_test()[0];
    assert!(m.relocate_order.is_some(), "the order never arrived");
    assert_eq!(m.state.kind(), MountStateKind::Emplaced);
    battle.step();
    assert_eq!(
        battle.mounts_for_test()[0].state.kind(),
        MountStateKind::Packing
    );
}

/// `metres` south of the gun, on either side of the 1.2 m within which it has arrived.
fn south_of_start(metres: f64) -> Point {
    Point {
        x: START.x,
        y: START.y + metres,
    }
}

fn relocate(destination: Point, facing_rad: f64) -> OrderPayload {
    OrderPayload::RelocateEmplaced {
        mount_id: 7,
        destination,
        facing_rad,
    }
}

/// Gives the order and enough time to pack, set up and turn; `true` if the gun was packed up.
fn run_order(battle: &mut Battle, payload: OrderPayload) -> bool {
    order(battle, payload);
    let mut packed = false;
    for _ in 0..2500 {
        battle.step();
        packed |= battle.mounts_for_test()[0].state.kind() == MountStateKind::Packed;
    }
    let m = &battle.mounts_for_test()[0];
    assert_eq!(m.state.kind(), MountStateKind::Emplaced, "{payload:?}");
    assert!(m.relocate_order.is_none(), "{payload:?} never ended");
    packed
}

#[test]
fn a_squad_order_to_where_its_gun_stands_ends_without_moving_or_locking_it() {
    for (metres, packs) in [(0.0, false), (0.9, false), (1.1, false), (1.3, true)] {
        let destination = south_of_start(metres);
        for payload in [
            OrderPayload::Hold {
                position: Some(destination),
            },
            OrderPayload::MoveAdvance {
                destination,
                route: None,
            },
        ] {
            let mut battle = battle(true);
            assert_eq!(run_order(&mut battle, payload), packs, "{payload:?}");
            let m = &battle.mounts_for_test()[0];
            // `battle` starts the gun locked, so this also shows that the order arrived.
            assert!(!m.locked_facing, "{payload:?}");
            let facing = if packs { FRAC_PI_2 } else { 0.0 };
            assert!(
                crew::angle_diff(m.facing_rad, facing) < 0.01,
                "{payload:?}: faces {:.2}",
                m.facing_rad
            );
        }
    }
}

#[test]
fn a_gun_relocated_to_where_it_stands_turns_to_the_ordered_facing_and_keeps_it() {
    for (metres, packs) in [(0.0, false), (1.1, false), (1.3, true)] {
        let mut battle = battle(true);
        let payload = relocate(south_of_start(metres), -FRAC_PI_2);
        assert_eq!(run_order(&mut battle, payload), packs, "{metres} m");
        let m = &battle.mounts_for_test()[0];
        assert!(m.locked_facing, "{metres} m");
        assert!(
            crew::angle_diff(m.facing_rad, -FRAC_PI_2) < 0.01,
            "{metres} m: faces {:.2}",
            m.facing_rad
        );
    }
}

/// Steps until the mount satisfies `reached`.
fn run_until(battle: &mut Battle, what: &str, reached: impl Fn(&MountRuntime) -> bool) {
    let done = (0..3000).any(|_| {
        battle.step();
        reached(&battle.mounts_for_test()[0])
    });
    assert!(done, "the gun never got to: {what}");
}

#[test]
fn a_squad_order_given_while_its_gun_is_dragged_or_set_up_is_carried_out() {
    let first = Point { x: 34.5, y: 30.5 };
    let second = Point { x: 34.5, y: 20.5 };
    for during in [MountStateKind::Packed, MountStateKind::SettingUp] {
        for payload in [
            OrderPayload::MoveAdvance {
                destination: second,
                route: None,
            },
            OrderPayload::Hold {
                position: Some(second),
            },
        ] {
            let mut battle = battle(true);
            order(
                &mut battle,
                OrderPayload::MoveAdvance {
                    destination: first,
                    route: None,
                },
            );
            run_until(&mut battle, "the first order", |m| m.state.kind() == during);
            order(&mut battle, payload);
            run_until(&mut battle, "the second order", |m| {
                m.relocate_order.is_some_and(|(dest, _)| dest == second)
            });
            // The crew stops setting up as soon as the order arrives.
            let now = match during {
                MountStateKind::SettingUp => MountStateKind::Packing,
                _ => during,
            };
            assert_eq!(battle.mounts_for_test()[0].state.kind(), now);
            run_until(&mut battle, "the second destination", |m| {
                m.state.kind() == MountStateKind::Emplaced
                    && m.position.distance(second) <= crew::RELOCATE_ARRIVAL_M
            });
            assert!(battle.mounts_for_test()[0].relocate_order.is_none());
        }
    }
}

#[test]
fn a_crew_that_stops_setting_up_packs_only_what_it_had_set_up() {
    let first = Point { x: 34.5, y: 30.5 };
    // The MG 08 takes 30 s to set up and 25 s to pack (ADR 0029).
    let (setup_ticks, pack_ticks) = (600.0, 500.0);
    for wait in [0, 200, 450] {
        let mut battle = battle(true);
        let move_to = |destination| OrderPayload::MoveAdvance {
            destination,
            route: None,
        };
        order(&mut battle, move_to(first));
        run_until(&mut battle, "set-up", |m| {
            m.state.kind() == MountStateKind::SettingUp
        });
        let began = battle.tick();
        for _ in 0..wait {
            battle.step();
        }
        order(&mut battle, move_to(START));
        run_until(&mut battle, "packing up again", |m| {
            m.state.kind() == MountStateKind::Packing
        });
        let stopped = battle.tick();
        run_until(&mut battle, "packed", |m| {
            m.state.kind() == MountStateKind::Packed
        });
        let expected = pack_ticks * f64::from(stopped - began) / setup_ticks;
        let took = f64::from(battle.tick() - stopped);
        assert!(
            (took - expected).abs() <= 1.0,
            "stopped after {} ticks: packed in {took}, expected {expected:.0}",
            stopped - began
        );
    }
}

/// The crew starts 8 m from the gun, which has been ordered to turn south before they reach it.
fn turn_ordered_before_the_crew_arrives() -> Battle {
    let mut sc = scenario(true);
    for u in sc.units.iter_mut().filter(|u| u.group == Some(2)) {
        u.position.x -= 8.0;
    }
    let mut battle = start(sc);
    order(
        &mut battle,
        OrderPayload::OrientEmplaced {
            mount_id: 7,
            target_point: Point { x: 22.5, y: 55.5 },
        },
    );
    run_until(&mut battle, "a waiting turn order", |m| {
        m.orient_order.is_some()
    });
    battle
}

#[test]
fn a_turn_ordered_while_the_gunner_is_away_waits_for_him() {
    let mut battle = turn_ordered_before_the_crew_arrives();
    run_until(&mut battle, "the ordered facing", |m| {
        m.state.kind() == MountStateKind::Emplaced
            && crew::angle_diff(m.facing_rad, FRAC_PI_2) < 0.01
    });
    let m = &battle.mounts_for_test()[0];
    assert!(m.orient_order.is_none() && m.locked_facing);
}

#[test]
fn a_fire_order_replaces_a_turn_still_waiting_for_the_gunner() {
    let mut battle = turn_ordered_before_the_crew_arrives();
    order(
        &mut battle,
        OrderPayload::FireOnBeatenZone {
            center: Point { x: 90.5, y: 30.5 },
            radius: 5.0,
        },
    );
    run_until(&mut battle, "firing on the zone", |m| {
        assert_ne!(m.state.kind(), MountStateKind::Pivoting);
        m.shots_fired > 0
    });
}
