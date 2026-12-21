//! A gun's facing after its squad is moved: free to turn onto enemies it sees, unlike a gun
//! ordered to a facing, and orders too short to pack the gun up for (ADR 0022 §6–§7).

use super::super::tests::{crew_unit, mg_scenario};
use super::*;
use crate::{
    mounts::{crew, MountState},
    Battle,
};
use std::f64::consts::FRAC_PI_2;

const START: Point = Point { x: 22.5, y: 30.5 };
const DEST: Point = Point { x: 62.5, y: 30.5 };

/// An MG squad at `START` facing east with its gun's facing locked, and an enemy due south of
/// `DEST` who holds his fire. With `screened`, a wall hides him from `START` but not from `DEST`.
fn battle(screened: bool) -> Battle {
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
    let mut battle = Battle::new(sc).unwrap();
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
