//! A field gun holds its fire rather than shell friends, its own crew, or the crest ahead of it,
//! and a gunner who cannot use his gun fights with his own weapon (ADR 0034).

use super::*;
use crate::{
    mounts::tests::{crew_unit, mg_scenario},
    spatial::SpatialGrid,
    terrain::TerrainCache,
    types::*,
    Battle,
};

const GUN: Point = Point { x: 20.5, y: 30.5 };
const ENEMY: u32 = 20;
const FRIEND: u32 = 30;
const GUNNER: usize = 0;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A 77 and its crew of three (units 1 to 3) facing an enemy `distance` metres to the east, and a
/// comrade at `friend`. Nobody can be hurt, and the enemy and the comrade are unarmed.
fn scenario(gun: &str, ammo: u32, distance: f64, friend: Point) -> Scenario {
    let crew = if gun == "mg-08" {
        "de-mg-crew-1914"
    } else {
        "de-gunner-1914"
    };
    let unarmed = |mut u: UnitPlacement| {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
        u
    };
    let units = vec![
        crew_unit(1, 0, crew, GUN, Some(1), vec![]),
        crew_unit(2, 0, crew, pt(19.6, 31.3), Some(1), vec![]),
        crew_unit(3, 0, crew, pt(19.6, 29.7), Some(1), vec![]),
        unarmed(crew_unit(
            ENEMY,
            1,
            "fr-infantry-1914",
            pt(GUN.x + distance, GUN.y),
            None,
            vec![],
        )),
        unarmed(crew_unit(
            FRIEND,
            0,
            "de-infantry-1914",
            friend,
            None,
            vec![],
        )),
    ];
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Gun".into(),
        faction: 0,
        leader: Some(1),
        ..Default::default()
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: gun.into(),
        position: GUN,
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: ammo,
        assigned_group: Some(1),
        ranged_in: Some(true),
    }];
    let mut s = mg_scenario(ArenaMap::flat(200, 60), 3, units, groups, mounts, None);
    s.factions[1].doctrine.mission = Some(Mission::Hold);
    s
}

/// Fights `seconds` with everyone kept unhurt and the enemy and the comrade kept in place.
/// Returns the gun's rounds and the gunner's own.
fn fight(s: Scenario, seconds: f64, jammed: bool) -> (u32, u32) {
    let places: Vec<(u32, Point)> = s.units.iter().map(|u| (u.id, u.position)).collect();
    let mut battle = Battle::new(s).expect("scenario starts");
    battle.identify_all_for_test();
    if jammed {
        battle.step();
        battle.mounts_mut_for_test()[0].jammed = true;
    }
    for _ in 0..(seconds / STEP) as u32 {
        for &(id, at) in &places {
            battle.bench_keep_unhurt(id, true);
            if id >= ENEMY {
                battle.bench_place(id, at);
            }
        }
        battle.step();
    }
    let gun = battle.mounts_for_test()[0].shots_fired;
    assert!(!battle.mounts_for_test()[0].destroyed, "the gun survives");
    (gun, battle.units_for_test()[GUNNER].combat.shots - gun)
}

#[test]
fn a_field_gun_does_not_shell_an_enemy_with_a_friend_beside_him() {
    let far = pt(120.5, 50.5);
    let near = pt(120.5, 35.5);
    assert_eq!(fight(scenario("fk-77", 10, 100.0, near), 20.0, false).0, 0);
    assert!(fight(scenario("fk-77", 10, 100.0, far), 20.0, false).0 > 0);
}

#[test]
fn a_field_gun_does_not_shell_an_ordered_area_that_reaches_a_friend_or_its_own_crew() {
    let rounds = |center: Point, friend: Point| {
        let mut s = scenario("fk-77", 10, 150.0, friend);
        s.groups[0].standing_plan = Some(OrderPlan {
            steps: vec![OrderStep {
                payload: OrderPayload::FireOnBeatenZone {
                    center,
                    radius: 3.0,
                },
                advance_when: StepCompletion::Immediate,
            }],
            contingencies: vec![],
        });
        // The enemy stays out of sight, so that only the order gives the gun work.
        s.units[3].position = pt(195.5, 55.5);
        s.map.obstacles.push(Obstacle {
            x: 185,
            y: 40,
            width: 1,
            height: 20,
            height_metres: 4.0,
        });
        fight(s, 20.0, false).0
    };
    let away = pt(20.5, 50.5);
    assert!(rounds(pt(80.5, 30.5), away) > 0);
    assert_eq!(rounds(pt(80.5, 30.5), pt(80.5, 41.0)), 0, "friend 10 m off");
    assert_eq!(rounds(pt(32.5, 30.5), away), 0, "its own crew in reach");
}

#[test]
fn a_machine_gun_still_fires_at_an_enemy_with_a_friend_beside_him() {
    let near = pt(120.5, 35.5);
    assert!(fight(scenario("mg-08", 250, 100.0, near), 20.0, false).0 > 0);
}

#[test]
fn a_field_gunner_uses_his_pistol_on_an_enemy_too_close_for_shells() {
    let (gun, own) = fight(scenario("fk-77", 10, 8.0, pt(20.5, 50.5)), 10.0, false);
    assert_eq!(gun, 0);
    assert!(own > 0, "the gunner defends himself");
}

#[test]
fn a_gunner_with_an_empty_gun_uses_his_own_weapon() {
    for gun in ["fk-77", "canon-75"] {
        let (_, own) = fight(scenario(gun, 1, 18.0, pt(20.5, 50.5)), 25.0, false);
        assert!(own > 0, "{gun}");
    }
}

#[test]
fn a_crew_serves_a_lost_gun_once_it_is_empty_or_destroyed() {
    let served = |ammo: u32, wreck: bool| {
        let mut battle = Battle::new(scenario("fk-77", ammo, 60.0, pt(5.5, 5.5))).unwrap();
        battle.step();
        if wreck {
            let gun = &mut battle.mounts_mut_for_test()[0];
            gun.destroyed = true;
            gun.crew.clear();
        }
        battle.step();
        let units = battle.units_for_test();
        (0..units.len())
            .filter(|&i| battle.serves_lost_gun_for_test(i))
            .map(|i| units[i].placement.id)
            .collect::<Vec<_>>()
    };
    assert!(
        served(20, false).is_empty(),
        "with rounds it is in the battle"
    );
    assert_eq!(served(0, false), [1, 2, 3], "empty");
    assert_eq!(served(20, true), [1, 2, 3], "destroyed");
}

#[test]
fn a_gunner_who_cannot_clear_a_jam_uses_his_own_weapon() {
    let mut s = scenario("mg-08", 500, 18.0, pt(20.5, 50.5));
    for crewman in &mut s.units[..3] {
        crewman.proficiencies = Some(vec![]);
    }
    let (gun, own) = fight(s, 10.0, true);
    assert_eq!(gun, 0);
    assert!(own > 0);
}

#[test]
fn a_gunner_with_a_working_gun_leaves_his_own_weapon_alone() {
    let (gun, own) = fight(scenario("mg-08", 500, 18.0, pt(20.5, 50.5)), 10.0, false);
    assert!(gun > 0);
    assert_eq!(own, 0);
}

#[test]
fn a_shell_needs_room_over_the_ground_just_ahead_of_the_gun() {
    let mut map = ArenaMap::flat(200, 60);
    let battle = Battle::new(scenario("canon-75", 5, 100.0, pt(20.5, 50.5))).unwrap();
    let mount = &battle.mounts_for_test()[0];
    let clears = |map: &ArenaMap| {
        let cache = TerrainCache::new(map);
        let units = battle.units_for_test();
        let mut spatial = SpatialGrid::new(map.width, map.height);
        spatial.rebuild(units);
        let world = WorldView {
            units,
            spatial: &spatial,
            terrain: cache.view(map),
            tick: 1,
        };
        clears_crest(mount, GUNNER, world, pt(120.5, 30.5), 1.0)
    };
    assert!(clears(&map));
    for y in 0..=60 {
        map.elevations[y * 201 + 30] = 1.0;
        map.elevations[y * 201 + 31] = 1.0;
    }
    assert!(!clears(&map), "a crest 1 m high ten metres ahead");
}
