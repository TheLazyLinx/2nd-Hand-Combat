//! Tests for `snapshot`: what a viewer is shown of the guns.

use super::tests::{crew_unit, mg_scenario};
use crate::{types::*, Battle};

#[test]
fn a_gun_in_brush_is_seen_by_its_own_height_not_by_the_observers() {
    // From 2 m up, the line to a point at eye height clears the 1.8 m brush nearly all the way; the
    // line to the gun's muzzle, half a metre off the ground, runs through it for two fifths.
    let mut map = ArenaMap::flat(260, 40);
    let (w, plateau) = (260, 6);
    for (i, s) in map.surfaces.iter_mut().enumerate() {
        if i % w > plateau {
            *s = Surface::Brush;
        }
    }
    for (i, e) in map.elevations.iter_mut().enumerate() {
        if i % (w + 1) < plateau {
            *e = 2.0;
        }
    }
    let post = Point { x: 233.5, y: 20.5 };
    let man = crew_unit(
        1,
        0,
        "fr-infantry-1914",
        Point { x: 3.5, y: 20.5 },
        None,
        vec![],
    );
    let gunner = crew_unit(
        2,
        1,
        "de-mg-crew-1914",
        Point { x: 250.5, y: 2.5 },
        None,
        vec![],
    );
    let gun = EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: post,
        facing_rad: std::f64::consts::PI,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(1),
        ammo_rounds: 250,
        assigned_group: None,
        ranged_in: None,
    };
    let sc = mg_scenario(map, 31, vec![man, gunner], vec![], vec![gun], None);
    let b = Battle::new(sc).unwrap();
    assert!(b
        .mounts_for_viewer(&Viewer::Faction { faction_id: 0 })
        .is_empty());
}

#[test]
fn a_manned_enemy_gun_is_shown_only_once_it_has_fired() {
    let gun = EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 60.5, y: 20.5 },
        facing_rad: std::f64::consts::PI,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(1),
        ammo_rounds: 250,
        assigned_group: None,
        ranged_in: None,
    };
    let near =
        |id, faction, def, x| crew_unit(id, faction, def, Point { x, y: 20.5 }, None, vec![]);
    let units = vec![
        near(1, 0, "fr-infantry-1914", 20.5),
        near(2, 1, "de-mg-crew-1914", 60.5),
    ];
    let map = ArenaMap::flat(80, 40);
    let mut b = Battle::new(mg_scenario(map, 31, units, vec![], vec![gun], None)).unwrap();
    let french = Viewer::Faction { faction_id: 0 };
    let sees_the_gunner = |b: &Battle| b.viewer_contacts(&french).iter().any(|c| c.currently_seen);
    b.step();
    assert!(sees_the_gunner(&b), "40 m off in the open");
    assert_eq!(b.mounts_for_viewer(&Viewer::AllSeeing)[0].crew_ids, [2]);
    assert!(b.mounts_for_viewer(&french).is_empty());

    b.mounts_mut_for_test()[0].shots_fired = 1;
    assert_eq!(b.mounts_for_viewer(&french).len(), 1);
}
