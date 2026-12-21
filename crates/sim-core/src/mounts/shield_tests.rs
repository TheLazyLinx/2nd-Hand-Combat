//! A field gun's shield as a plate that rounds strike (ADR 0034), and the time its crew takes
//! to shift the trail. The fear felt behind it is tested with suppression.

use super::tests::crew_unit;
use super::*;
use crate::{
    ballistics::{trace_shot, NearMiss, ShotParams, ShotTrace},
    definitions::catalog,
    spatial::SpatialGrid,
    terrain::TerrainCache,
    test_builders::scenario,
    Battle,
};

const GUN: Point = Point { x: 20.5, y: 20.5 };
const CREW: std::ops::RangeInclusive<usize> = 1..=6;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Unit 1 (index 0) is a German rifleman at `shooter`; indices 1 to 6 are the crew of a 75 facing
/// east in `state`, at their places around the gun; index 7 is a Frenchman 8 m behind it.
fn gun_and_rifleman(shooter: Point, state: MountStateKind) -> Scenario {
    let crew = |id, x, y| crew_unit(id, 0, "fr-gunner-1914", pt(x, y), Some(1), vec![]);
    let mut s = scenario(
        ArenaMap::flat(60, 40),
        vec![
            crew_unit(1, 1, "de-infantry-1914", shooter, None, vec![]),
            crew(2, 20.5, 20.5),
            crew(3, 19.6, 21.3),
            crew(4, 19.2, 19.7),
            crew(5, 18.9, 20.5),
            crew(6, 18.4, 21.3),
            crew(7, 19.6, 19.7),
            crew_unit(8, 0, "fr-infantry-1914", pt(12.5, 20.5), None, vec![]),
        ],
    );
    s.emplaced_weapons.push(EmplacedWeaponPlacement {
        id: 1,
        definition_id: "canon-75".into(),
        position: GUN,
        facing_rad: 0.0,
        initial_state: state,
        initial_faction: Some(0),
        assigned_group: Some(1),
        ammo_rounds: 20,
        ranged_in: Some(true),
    });
    s.groups = vec![GroupDefinition {
        id: 1,
        name: "Gun".into(),
        faction: 0,
        parent: None,
        leader: Some(2),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    s
}

/// The units of that scenario with the gun's plate given to the men beside it, after `change`.
fn sheltered(shooter: Point, change: impl FnOnce(&mut MountRuntime)) -> Vec<Unit> {
    let s = gun_and_rifleman(shooter, MountStateKind::Emplaced);
    let mut units: Vec<Unit> = s.units.iter().cloned().map(Unit::new).collect();
    let mut mounts = MountSystem::new(&s, units.len());
    change(&mut mounts.mounts[0]);
    shield::refresh(&mounts.mounts, &mut units);
    units
}

/// One round without spread from index 0 at `aim`, `aim_height` metres above the ground.
fn round_at(units: &[Unit], aim: Point, aim_height: f64) -> (ShotTrace, Vec<NearMiss>) {
    let map = ArenaMap::flat(60, 40);
    let cache = TerrainCache::without_neighbors(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut near = Vec::new();
    let params = ShotParams {
        shooter_idx: 0,
        aim_pos: aim,
        aim_height,
        max_range: 60.0,
        sigma_rad: 0.0,
        suppression_pad: 3.0,
        ballistics: None,
        range_factor: 1.0,
    };
    let trace = trace_shot(units, &spatial, cache.view(&map), params, &mut 7, &mut near);
    (trace, near)
}

#[test]
fn the_shield_stops_rounds_from_the_front_for_the_whole_crew() {
    let units = sheltered(pt(50.5, 20.5), |_| {});
    for i in CREW {
        let man = units[i].nav.position;
        let (trace, near) = round_at(&units, man, 0.5);
        assert_eq!(trace.kind, ImpactKind::Obstacle, "crewman {i}");
        assert_eq!(trace.hit_unit_idx, None, "crewman {i}");
        assert!((trace.impact.x - 21.0).abs() < 1e-6, "ends on the plate");
        assert!(near.is_empty(), "a stopped round passes nobody behind it");
    }
}

#[test]
fn the_shield_stops_nothing_from_the_side_from_behind_or_over_its_edge() {
    for shooter in [pt(24.5, 35.5), pt(20.5, 35.5), pt(15.5, 20.5)] {
        let units = sheltered(shooter, |_| {});
        let (trace, _) = round_at(&units, GUN, 0.5);
        assert_eq!(trace.kind, ImpactKind::Soldier, "from {shooter:?}");
    }
    let units = sheltered(pt(50.5, 20.5), |_| {});
    let (trace, near) = round_at(&units, GUN, shield::Plate::TOP_M + 0.6);
    assert_ne!(trace.kind, ImpactKind::Obstacle, "passes over the plate");
    assert!(!near.is_empty(), "and past the crew's heads");
}

#[test]
fn the_crew_fires_out_past_its_own_shield() {
    let mut units = sheltered(pt(50.5, 20.5), |_| {});
    units.swap(0, 1);
    let (trace, _) = round_at(&units, pt(50.5, 20.5), 0.5);
    assert_eq!(trace.hit_unit_idx, Some(1), "reaches the enemy in front");
}

#[test]
fn the_shield_stands_until_the_gun_is_packed_or_wrecked() {
    let covered = |change: fn(&mut MountRuntime)| {
        let units = sheltered(pt(50.5, 20.5), change);
        let covered = CREW.filter(|&i| units[i].combat.gun_shield.is_some());
        assert!(units[0].combat.gun_shield.is_none() && units[7].combat.gun_shield.is_none());
        covered.count()
    };
    assert_eq!(covered(|_| {}), 6);
    assert_eq!(
        covered(|m| m.state = MountState::Pivoting {
            target_facing_rad: 0.1,
            ready_tick: 100
        }),
        6,
        "while the trail is shifted"
    );
    assert_eq!(covered(|m| m.gunner = None), 6, "with the gunner down");
    assert_eq!(covered(|m| m.state = MountState::Packed), 0);
    assert_eq!(covered(|m| m.destroyed = true), 0);
    assert_eq!(covered(|m| m.spec = &spec::MG_08), 0, "no shield on an MG");
}

#[test]
fn a_small_trail_shift_is_quicker_than_swinging_the_gun_round() {
    for id in ["canon-75", "fk-77"] {
        let gun = mount_spec(id).unwrap();
        let [small, quarter, about] =
            [7.0_f64, 90.0, 180.0].map(|d| gun.turn_seconds(d.to_radians()));
        assert!((2.0..3.0).contains(&small), "{id}: {small} s");
        assert_eq!(quarter, gun.pivot_seconds);
        assert_eq!(about, gun.pivot_seconds);
    }
    let mg = mount_spec("mg-08").unwrap();
    assert_eq!(mg.turn_seconds(0.1), mg.pivot_seconds, "MGs are unchanged");
}

/// Issue #119: on the crest's eastern edge, where the mill hamlet's 75 first stood in full view of
/// the ridge, it lost its crew before it could fire a round.
#[test]
fn a_75_in_full_view_of_the_ridge_gets_into_action() {
    let hamlet = catalog().scenarios.into_iter();
    let mut s = hamlet
        .filter(|p| p.id == "hamlet-1914")
        .map(|p| p.scenario)
        .next()
        .unwrap();
    let gun = s.emplaced_weapons.iter_mut().find(|m| m.id == 3).unwrap();
    let shift = pt(108.5 - gun.position.x, 121.5 - gun.position.y);
    (gun.position, gun.facing_rad) = (pt(108.5, 121.5), 0.0);
    for u in s.units.iter_mut().filter(|u| u.group == Some(6)) {
        u.position = pt(u.position.x + shift.x, u.position.y + shift.y);
    }
    let mut fired = 0;
    for seed in 1..=3 {
        s.seed = seed;
        let mut battle = Battle::new(s.clone()).unwrap();
        let mut shots = 0;
        for _ in 0..400 {
            battle.step();
            let mounts = battle.snapshot().emplaced_weapons;
            shots = shots.max(mounts.iter().find(|m| m.id == 3).unwrap().shots_fired);
            if shots > 0 {
                break;
            }
        }
        fired += u32::from(shots > 0);
    }
    assert!(fired >= 2, "the 75 fired in {fired} of 3 battles");
}
