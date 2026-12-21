//! Field binocular tests (ADR 0028): when glasses are up, the longer sight they give in a battle,
//! and the friendly observer who lets a heavy MG range on a strike its gunner cannot see.

use super::*;
use crate::{
    battle::Battle,
    terrain::TerrainCache,
    test_builders::{hold_soldier, scenario},
    types::*,
};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn officer_without_glasses(id: u32, at: Point) -> UnitPlacement {
    let entries = [("m1892-revolver", 1), ("8mm-92", 24), ("sabre-1882", 1)]
        .iter()
        .map(|&(item, quantity)| LoadoutEntry {
            item_id: item.into(),
            quantity,
        })
        .collect();
    UnitPlacement {
        loadout: Some(UnitLoadout::Inline { entries }),
        ..hold_soldier(id, 0, "fr-officer-1914", at, None)
    }
}

#[test]
fn glasses_are_up_only_while_still_steady_and_not_fighting() {
    let officer = Unit::new(hold_soldier(1, 0, "fr-officer-1914", pt(10.5, 10.5), None));
    assert!(
        glasses_up(&officer, false, 100),
        "standing still, unpinned, not firing"
    );
    assert!(!glasses_up(&officer, true, 100), "moved last tick");

    let mut fired = officer.clone();
    fired.combat.revealed_until = 101;
    assert!(
        !glasses_up(&fired, false, 100),
        "fired within the reveal window"
    );
    assert!(glasses_up(&fired, false, 101), "the window has passed");

    let mut pinned = officer.clone();
    pinned.morale.as_mut().expect("1914 morale").pinned = true;
    assert!(!glasses_up(&pinned, false, 100), "pinned");

    let mut charging = officer.clone();
    charging.combat.behavior = Behavior::Charging;
    assert!(!glasses_up(&charging, false, 100), "charging");

    let rifleman = Unit::new(hold_soldier(2, 0, "fr-infantry-1914", pt(12.5, 10.5), None));
    assert!(!glasses_up(&rifleman, false, 100), "riflemen carry none");
    let bare = Unit::new(officer_without_glasses(3, pt(14.5, 10.5)));
    assert!(
        !glasses_up(&bare, false, 100),
        "an officer who left them behind"
    );
}

#[test]
fn update_sets_binocular_range_and_body_reads_it() {
    let mut units = vec![
        Unit::new(hold_soldier(1, 0, "fr-officer-1914", pt(10.5, 10.5), None)),
        Unit::new(hold_soldier(2, 0, "fr-officer-1914", pt(12.5, 10.5), None)),
        Unit::new(hold_soldier(3, 0, "fr-infantry-1914", pt(14.5, 10.5), None)),
    ];
    update(&mut units, &[false, true, false], 10);
    assert_eq!(units[0].spotting_range(), BINOCULAR_SPOTTING_RANGE_M);
    assert_eq!(units[1].perception.optics_range, 0.0, "he moved");
    assert_eq!(units[1].spotting_range(), units[1].def.spotting_range);
    assert_eq!(units[2].perception.optics_range, 0.0);
}

/// Whether the French officer (ID 1, at 10.5, 10.5) knows of the German rifleman about 400 m
/// away, along the diagonal of a largest-size map, after ten seconds.
fn officer_sees_at_400_m(officer: UnitPlacement) -> bool {
    let mut map = ArenaMap::flat(384, 256);
    map.patrol.clear();
    let german = hold_soldier(2, 1, "de-infantry-1914", pt(370.5, 184.5), None);
    let mut battle = Battle::new(scenario(map, vec![officer, german])).unwrap();
    for _ in 0..200 {
        battle.step();
    }
    let me = battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == 1)
        .unwrap();
    me.perception.threats().iter().any(|t| t.id == 2)
}

#[test]
fn binoculars_spot_an_enemy_beyond_the_naked_eye() {
    // 400 m is past the 300 m eye but inside the 450 m glasses; open, flat ground.
    let with = hold_soldier(1, 0, "fr-officer-1914", pt(10.5, 10.5), None);
    assert!(officer_sees_at_400_m(with));
    assert!(!officer_sees_at_400_m(officer_without_glasses(
        1,
        pt(10.5, 10.5)
    )));
}

/// The French officer at (10.5, 10.5), and about 400 m off along the diagonal an objective and an
/// unmanned German gun. A German behind a pillar, unseen, has taken the objective.
fn distant_post(officer: UnitPlacement) -> Battle {
    let post = pt(370.5, 184.5);
    let mut map = ArenaMap::flat(384, 256);
    map.patrol.clear();
    map.obstacles.push(Obstacle {
        x: 367,
        y: 185,
        width: 1,
        height: 1,
        height_metres: 4.0,
    });
    let mut battle = Battle::new(Scenario {
        objective_zones: vec![ObjectiveZoneDefinition {
            id: 1,
            name: "Post".into(),
            shape: ObjectiveZoneShape::Circle {
                center: post,
                radius: 3.0,
            },
            hold_seconds: 45.0,
            initial_owner: None,
        }],
        emplaced_weapons: vec![EmplacedWeaponPlacement {
            id: 1,
            definition_id: "mg-08".into(),
            position: pt(350.5, 200.5),
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(1),
            ammo_rounds: 250,
            assigned_group: None,
            ranged_in: None,
        }],
        ..scenario(
            map,
            vec![
                officer,
                hold_soldier(2, 1, "de-infantry-1914", pt(369.5, 186.7), None),
            ],
        )
    })
    .unwrap();
    for _ in 0..910 {
        battle.step();
    }
    let officer = &battle.units_for_test()[0];
    assert!(officer.perception.threats().is_empty(), "he stays unseen");
    battle
}

#[test]
fn binoculars_reach_objectives_and_guns_beyond_the_naked_eye() {
    let viewer = Viewer::Faction { faction_id: 0 };
    let owner = |b: &Battle, v: &Viewer| b.objectives_for_viewer(v)[0].owner;
    let at = pt(10.5, 10.5);

    let mut with = distant_post(hold_soldier(1, 0, "fr-officer-1914", at, None));
    assert_eq!(owner(&with, &Viewer::AllSeeing), Some(1));
    assert_eq!(owner(&with, &viewer), Some(1));
    assert_eq!(with.mounts_for_viewer(&viewer).len(), 1);
    with.units_mut_for_test()[0].perception.optics_range = 0.0;
    assert!(with.mounts_for_viewer(&viewer).is_empty(), "glasses down");

    let without = distant_post(officer_without_glasses(1, at));
    assert_eq!(owner(&without, &Viewer::AllSeeing), Some(1));
    assert_eq!(owner(&without, &viewer), None);
    assert!(without.mounts_for_viewer(&viewer).is_empty());
}

/// A gunner with his eye lowered to 0.6 m, a 1 m wall 20 m ahead, and a burst strike 200 m out:
/// the wall hides the strike from him, but not from a standing man's 1.6 m eye.
fn strike_world(observer_at: Point, observer_faction: u32) -> (ArenaMap, Vec<Unit>, Point) {
    let mut map = ArenaMap::flat(260, 60);
    map.patrol.clear();
    map.obstacles.push(Obstacle {
        x: 30,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 1.0,
    });
    let mut gunner = Unit::new(hold_soldier(1, 0, "de-mg-crew-1914", pt(10.5, 10.5), None));
    gunner.crouch = 1.0;
    let mut observer = Unit::new(hold_soldier(
        2,
        observer_faction,
        "de-officer-1914",
        observer_at,
        None,
    ));
    observer.perception.optics_range = BINOCULAR_SPOTTING_RANGE_M;
    (map, vec![gunner, observer], pt(210.5, 11.5))
}

#[test]
fn an_observer_with_glasses_up_sees_the_strike_the_low_gunner_cannot() {
    let (map, mut units, strike) = strike_world(pt(10.5, 12.5), 0);
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    assert!(
        !map::visible_t(
            terrain,
            units[0].nav.position,
            strike,
            units[0].body().eye_height(),
            BEATEN_ZONE_AIM_HEIGHT_M,
        ),
        "the wall hides the strike from the gunner"
    );
    assert!(observer_sees_strike(&units, terrain, 0, strike));

    units[1].perception.optics_range = 0.0;
    assert!(
        !observer_sees_strike(&units, terrain, 0, strike),
        "glasses down: no correction"
    );
}

#[test]
fn the_observer_must_be_friendly_and_within_voice_of_the_gunner() {
    // 40 m off the gun: beyond a 30 m voice even before the gun's din.
    let (map, units, strike) = strike_world(pt(10.5, 50.5), 0);
    let cache = TerrainCache::without_neighbors(&map);
    assert!(!observer_sees_strike(&units, cache.view(&map), 0, strike));

    let (map, units, strike) = strike_world(pt(10.5, 12.5), 1);
    let cache = TerrainCache::without_neighbors(&map);
    assert!(
        !observer_sees_strike(&units, cache.view(&map), 0, strike),
        "an enemy's binoculars do not range our gun"
    );
}
