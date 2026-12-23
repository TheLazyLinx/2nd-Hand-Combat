//! Who mans a gun and when, where its crew stands, and how it moves: a packed gun without orders
//! is set up, a gun that cannot fire holds nobody, a captured one takes two men, idle infantry
//! take over one left behind, and a crew drags its gun together (ADR 0022 §3, §7).

use super::*;
use crate::{
    mounts::tests::{crew_unit, mg_scenario},
    Battle,
};

const GUN: Point = Point { x: 40.5, y: 40.5 };
const OWN: &str = "de-mg-crew-1914";
const RIFLEMAN: &str = "de-infantry-1914";

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn group(id: u32, faction: u32, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Group {id}"),
        faction,
        leader: Some(leader),
        ..Default::default()
    }
}

/// An MG 08 at `GUN` facing east, held by faction 0 and owned by group 1, with `men` as
/// `(id, faction, definition, place, group)`. A Frenchman far off in the corner, behind a wall,
/// keeps the battle going. Everyone holds.
fn battle(ammo: u32, state: MountStateKind, men: &[(u32, u32, &str, Point, u32)]) -> Battle {
    let mut units: Vec<UnitPlacement> = men
        .iter()
        .map(|&(id, f, def, at, g)| crew_unit(id, f, def, at, Some(g), vec![]))
        .collect();
    let far = pt(190.5, 75.5);
    units.push(crew_unit(99, 1, "fr-infantry-1914", far, None, vec![]));
    let mut groups: Vec<GroupDefinition> = Vec::new();
    for &(id, f, _, _, g) in men {
        if groups.iter().all(|known| known.id != g) {
            groups.push(group(g, f, id));
        }
    }
    if groups.iter().all(|g| g.id != 1) {
        units.push(crew_unit(98, 0, OWN, pt(190.5, 5.5), Some(1), vec![]));
        groups.push(group(1, 0, 98));
    }
    let gun = EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: GUN,
        facing_rad: 0.0,
        initial_state: state,
        initial_faction: Some(0),
        ammo_rounds: ammo,
        assigned_group: Some(1),
        ranged_in: None,
    };
    let mut map = ArenaMap::flat(200, 80);
    for (y, height) in [(0, 12), (68, 12)] {
        map.obstacles.push(Obstacle {
            x: 180,
            y,
            width: 1,
            height,
            height_metres: 4.0,
        });
    }
    let mut s = mg_scenario(map, 5, units, groups, vec![gun], None);
    s.factions[1].doctrine.mission = Some(Mission::Hold);
    Battle::new(s).expect("scenario starts")
}

fn run(battle: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP) as u32 {
        battle.step();
    }
}

fn kind(battle: &Battle) -> MountStateKind {
    battle.mounts_for_test()[0].state.kind()
}

fn crew_ids(battle: &Battle) -> Vec<u32> {
    let units = battle.units_for_test();
    let gun = &battle.mounts_for_test()[0];
    let mut ids: Vec<u32> = gun.crew.iter().map(|&i| units[i].placement.id).collect();
    ids.sort_unstable();
    ids
}

/// The five places of the MG team template.
fn team() -> Vec<(u32, u32, &'static str, Point, u32)> {
    [
        (-1.8, -1.6),
        (0.0, 0.0),
        (-0.9, 0.8),
        (-0.9, -0.8),
        (-2.34, 0.0),
    ]
    .iter()
    .zip(1..)
    .map(|(&(x, y), id)| (id, 0, OWN, pt(GUN.x + x, GUN.y + y), 1))
    .collect()
}

#[test]
fn a_packed_gun_with_no_orders_is_set_up_on_its_placed_facing() {
    let mut b = battle(500, MountStateKind::Packed, &team());
    run(&mut b, 32.0);
    assert_eq!(kind(&b), MountStateKind::Emplaced);
    let gun = &b.mounts_for_test()[0];
    assert!(gun.facing_rad.abs() < 0.01 && gun.position.distance(GUN) < 1.5);
}

#[test]
fn nobody_takes_over_a_gun_that_cannot_fire() {
    let french = "fr-infantry-1914";
    let passer_by = [(10, 1, french, pt(41.5, 41.0), 2)];
    let mut empty = battle(0, MountStateKind::Emplaced, &passer_by);
    run(&mut empty, 2.0);
    assert_eq!(empty.mounts_for_test()[0].gunner, None);
    let mut loaded = battle(200, MountStateKind::Emplaced, &passer_by);
    run(&mut loaded, 2.0);
    assert_eq!(crew_ids(&loaded), vec![10]);
}

#[test]
fn a_captured_gun_is_left_once_it_is_empty() {
    let captor = [(10, 1, "fr-infantry-1914", pt(41.5, 41.0), 2)];
    let mut b = battle(200, MountStateKind::Emplaced, &captor);
    run(&mut b, 2.0);
    let gun = &mut b.mounts_mut_for_test()[0];
    (gun.loaded_rounds, gun.reserve_rounds) = (0, 0);
    run(&mut b, 0.2);
    assert!(crew_ids(&b).is_empty());
}

#[test]
fn a_squad_that_captures_a_gun_leaves_two_men_with_it_and_not_its_leader() {
    let squad: Vec<_> = (0..6)
        .map(|k| {
            let def = if k == 0 {
                "fr-nco-1914"
            } else {
                "fr-infantry-1914"
            };
            (10 + k, 1, def, pt(41.5 + f64::from(k), 41.0), 2)
        })
        .collect();
    let mut b = battle(200, MountStateKind::Emplaced, &squad);
    run(&mut b, 3.0);
    let crew = crew_ids(&b);
    assert_eq!(crew.len(), 2);
    assert!(!crew.contains(&10), "the squad leader stays with his men");
}

/// A crewed gun whose crew is then lost, with a German rifle squad 20 m away.
fn gun_left_with_infantry_near(def: &str) -> Battle {
    let mut men = team();
    men.extend((0..4).map(|k| (20 + k, 0, def, pt(20.5, 38.5 + 1.5 * f64::from(k)), 2)));
    let mut b = battle(500, MountStateKind::Emplaced, &men);
    run(&mut b, 1.0);
    b
}

fn lose_the_crew(b: &mut Battle) {
    for u in b.units_mut_for_test().iter_mut().take(5) {
        u.vitals.hp = 0.0;
        u.combat.behavior = Behavior::Dead;
    }
}

#[test]
fn idle_infantry_near_a_gun_that_lost_its_crew_go_and_man_it() {
    let mut b = gun_left_with_infantry_near(RIFLEMAN);
    assert!(!crew_ids(&b).contains(&20));
    lose_the_crew(&mut b);
    run(&mut b, 40.0);
    let crew = crew_ids(&b);
    assert_eq!(crew.len(), 2, "{crew:?}");
    let gun = &b.mounts_for_test()[0];
    let gunner = &b.units_for_test()[gun.gunner.unwrap()];
    assert!(gunner.nav.position.distance(GUN) <= SEAT_RADIUS_M);
}

#[test]
fn infantry_under_fire_do_not_leave_their_place_for_a_gun() {
    let mut b = gun_left_with_infantry_near(RIFLEMAN);
    lose_the_crew(&mut b);
    for _ in 0..200 {
        for u in b.units_mut_for_test().iter_mut().skip(5) {
            if let Some(m) = u.morale.as_mut() {
                m.suppression = 20.0;
            }
        }
        b.step();
    }
    assert_eq!(b.mounts_for_test()[0].gunner, None);
}

#[test]
fn every_crewman_has_a_place_of_his_own() {
    let mut men = team();
    // They come up to the gun in file, each making for his place from the same side.
    for (k, m) in men.iter_mut().enumerate() {
        m.3 = pt(GUN.x - 4.0 - 0.8 * k as f64, GUN.y);
    }
    let mut b = battle(500, MountStateKind::Emplaced, &men);
    run(&mut b, 15.0);
    let units = b.units_for_test();
    for i in 0..5 {
        for j in i + 1..5 {
            let apart = units[i].nav.position.distance(units[j].nav.position);
            assert!(apart > 0.5, "men {i} and {j} are {apart:.2} m apart");
        }
    }
}

#[test]
fn a_crew_under_fire_drags_its_gun_together() {
    let mut b = battle(500, MountStateKind::Packed, &team());
    b.mounts_mut_for_test()[0].relocate_order = Some((pt(80.5, 40.5), 0.0));
    let (mut dragging, mut helped) = (0, 0);
    for tick in 0..2400 {
        for u in b.units_mut_for_test().iter_mut().take(5) {
            u.perception.remember_for_test(pt(170.5, 40.5), tick);
            if let Some(m) = u.morale.as_mut() {
                (m.suppression, m.morale) = (15.0, 100.0);
            }
        }
        b.step();
        if kind(&b) != MountStateKind::Packed {
            break;
        }
        let units = b.units_for_test();
        let g = units[b.mounts_for_test()[0].gunner.unwrap()].nav.position;
        dragging += 1;
        let near = |u: &Unit| u.nav.position.distance(g) <= LOADER_ASSIST_RADIUS_M;
        helped += u32::from(units[..5].iter().filter(|u| near(u)).count() >= 2);
    }
    assert!(dragging > 100);
    assert!(helped * 10 >= dragging * 9, "helped {helped} of {dragging}");
    assert_eq!(kind(&b), MountStateKind::SettingUp, "the gun arrives");
}

#[test]
fn two_crewmen_who_change_sides_do_not_stop_on_one_spot() {
    let mut men = team();
    // The loader and the third man begin in each other's place.
    (men[2].3, men[3].3) = (men[3].3, men[2].3);
    let mut b = battle(500, MountStateKind::Emplaced, &men);
    run(&mut b, 10.0);
    let units = b.units_for_test();
    let apart = units[2].nav.position.distance(units[3].nav.position);
    assert!(apart > 1.0, "they are {apart:.2} m apart");
}

#[test]
fn a_trained_man_relieves_an_untrained_gunner() {
    let men = [
        (1, 0, RIFLEMAN, GUN, 1),
        (2, 0, OWN, pt(GUN.x - 9.0, GUN.y), 1),
    ];
    let mut b = battle(500, MountStateKind::Emplaced, &men);
    b.mounts_mut_for_test()[0].gunner = Some(0);
    run(&mut b, 15.0);
    let gun = &b.mounts_for_test()[0];
    assert_eq!((gun.gunner, gun.loader), (Some(1), Some(0)));
    let units = b.units_for_test();
    assert!(units[1].nav.position.distance(GUN) <= SEAT_RADIUS_M);
}
