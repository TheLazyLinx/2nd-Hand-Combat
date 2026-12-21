//! Which soldiers must receive an order for the gun it names to obey (`orders.rs`).

use super::tests::{crew_unit, mg_scenario};
use super::*;
use crate::Battle;

const GUN: Point = Point { x: 60.5, y: 30.5 };

/// Officer 1; squad 2, which owns and crews gun 7 at `GUN`; and squad 3, one
/// rifleman beside the officer.
fn battle(officer: Point) -> Battle {
    let mut map = ArenaMap::flat(200, 60);
    // Screens the enemy, so nobody fights during the test.
    map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let near = |p: Point, dx: f64, dy: f64| Point {
        x: p.x + dx,
        y: p.y + dy,
    };
    let crew = "de-mg-crew-1914";
    let units = vec![
        crew_unit(1, 0, "de-officer-1914", officer, None, vec![]),
        crew_unit(2, 0, crew, GUN, Some(2), vec![]),
        crew_unit(3, 0, crew, near(GUN, -0.9, 0.7), Some(2), vec![]),
        crew_unit(
            4,
            0,
            "de-infantry-1914",
            near(officer, 0.0, 4.0),
            Some(3),
            vec![],
        ),
        crew_unit(
            20,
            1,
            "fr-officer-1914",
            Point { x: 190.5, y: 30.5 },
            None,
            vec![],
        ),
    ];
    let group = |id, leader| GroupDefinition {
        id,
        name: format!("Squad {id}"),
        faction: 0,
        parent: None,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let mount = EmplacedWeaponPlacement {
        id: 7,
        definition_id: "mg-08".into(),
        position: GUN,
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(2),
        ranged_in: None,
    };
    let config = OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: true,
    };
    let groups = vec![group(2, 2), group(3, 4)];
    let mut sc = mg_scenario(map, 19, units, groups, vec![mount], Some(config));
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    Battle::new(sc).unwrap()
}

/// Gives `payload` to `target` and allows time for delivery, packing, moving and setting up.
/// `true` if the gun turned or moved.
fn gun_obeys(officer: Point, target: OrderTarget, payload: OrderPayload) -> bool {
    let mut battle = battle(officer);
    battle.step();
    battle
        .queue_order(OrderInput {
            target,
            payload,
            plan: None,
        })
        .expect("order queues");
    for _ in 0..2500 {
        battle.step();
    }
    let m = &battle.mounts_for_test()[0];
    assert_eq!(m.state.kind(), MountStateKind::Emplaced);
    let obeyed = crew::angle_diff(m.facing_rad, std::f64::consts::FRAC_PI_2) < 0.01;
    assert_eq!(
        m.locked_facing, obeyed,
        "an order not received changes nothing"
    );
    assert!(obeyed || (m.facing_rad == 0.0 && m.position == GUN));
    obeyed
}

#[test]
fn a_gun_obeys_an_order_naming_it_only_when_its_squad_or_crew_received_it() {
    let beside_gun = Point { x: 52.5, y: 30.5 };
    let far_away = Point { x: 10.5, y: 30.5 };
    let squad = |group_id| OrderTarget::Group { group_id };
    let shout = OrderTarget::NearbyVoice { radius_m: 20.0 };
    for payload in [
        OrderPayload::OrientEmplaced {
            mount_id: 7,
            target_point: Point { x: 60.5, y: 55.5 },
        },
        OrderPayload::RelocateEmplaced {
            mount_id: 7,
            destination: Point { x: 64.5, y: 30.5 },
            facing_rad: std::f64::consts::FRAC_PI_2,
        },
    ] {
        for (officer, target, obeys, case) in [
            (beside_gun, squad(2), true, "its own squad"),
            (beside_gun, squad(3), false, "another squad"),
            (beside_gun, shout, true, "crew within earshot"),
            (far_away, shout, false, "only others within earshot"),
        ] {
            assert_eq!(
                gun_obeys(officer, target, payload),
                obeys,
                "{case}: {payload:?}"
            );
        }
    }
}
