//! Gameplay tests for the opt-in v10 battlefield.
use super::*;
use crate::{
    mounts::MountSystem,
    terrain::TerrainCache,
    test_builders::{hold_soldier, scenario},
    Battle,
};

pub(super) fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}
pub(super) fn fixture() -> Scenario {
    let mut m = ArenaMap::flat(80, 40);
    m.battlefield = Some(Battlefield {
        rooms: vec![Room {
            x: 30,
            y: 10,
            material: Material::Timber,
            ..Default::default()
        }],
        batteries: vec![Battery {
            faction: 0,
            gun: "canon-75".into(),
            rounds: 2,
            start_seconds: 1,
            interval_seconds: 2,
            shell: Shell::He,
            target: point(33.5, 13.5),
            lift_for_friendlies: true,
            hold_for_orders: false,
            requested: true,
            fall: None,
        }],
    });
    scenario(
        m,
        vec![
            hold_soldier(1, 0, "infantry", point(3.5, 4.5), None),
            hold_soldier(2, 1, "infantry", point(74.5, 34.5), None),
        ],
    )
}
pub(super) fn shot(at: Point) -> Strike {
    Strike {
        at,
        burst: at,
        faction: 0,
        shell: Shell::He,
        shooter: None,
    }
}

#[test]
fn room_has_a_walkable_door_and_a_sill_and_a_breach_updates_routes() {
    let mut m = fixture().map;
    let mut cache = TerrainCache::new(&m);
    assert!(!cache.occupied[10 * 80 + 33]);
    assert!(cache.occupied[13 * 80 + 30]);
    assert_eq!(cache.obstacle_height[13 * 80 + 30], 0.85);
    assert!(cache.neighbor_distance[9 * 80 + 33]
        .iter()
        .any(|d| d.is_finite()));
    let mut d = TerrainDelta::default();
    let shots = [shot(point(30.5, 12.5))];
    m.surfaces[12 * 80 + 31] = Surface::Woodland;
    assert!(deform(&mut m, &mut d, &shots, &mut vec![]));
    cache.refresh(&m, &shots);
    assert!(!cache.occupied[12 * 80 + 30]);
    assert_eq!(m.surfaces[12 * 80 + 30], Surface::Mud);
    assert_eq!(m.surfaces[12 * 80 + 31], Surface::Open);
    assert_eq!(d.roofs, vec![10 * 80 + 30]);
    assert_eq!(
        cache.neighbor_distance,
        TerrainCache::new(&m).neighbor_distance
    );
    assert_eq!(fixture().map.elevations[12 * 81 + 30], 0.);
    assert!(m.elevations[12 * 81 + 30] < 0.);
}

#[test]
fn stone_resists_a_hit_and_shrapnel_does_not_deform_the_map() {
    let mut m = fixture().map;
    m.battlefield.as_mut().unwrap().rooms[0].material = Material::Stone;
    let mut d = TerrainDelta::default();
    let at = point(30.5, 12.5);
    assert!(!deform(
        &mut m,
        &mut d,
        &[Strike {
            shell: Shell::Shrapnel,
            ..shot(at)
        }],
        &mut vec![]
    ));
    assert_eq!(d.revision, 0);
    assert!(deform(&mut m, &mut d, &[shot(at)], &mut vec![]));
    assert_eq!(d.roofs.len(), 0);
    assert!(d.walls.contains(&(12 * 80 + 30, 110)));
    assert!(deform(&mut m, &mut d, &[shot(at)], &mut vec![]));
    assert!(d.walls.contains(&(12 * 80 + 30, 0)));
    assert_eq!(d.craters.len(), 1);
}

#[test]
fn friendly_lift_preserves_ammunition_and_a_restart_restores_the_map() {
    let mut s = fixture();
    s.units[0].position = point(29.5, 15.5);
    let mut safe = Battle::new(s.clone()).unwrap();
    for _ in 0..20 {
        safe.step();
    }
    assert_eq!(
        safe.viewer_frame(&Viewer::AllSeeing)
            .terrain_delta()
            .revision,
        0
    );
    s.map.battlefield.as_mut().unwrap().batteries[0].lift_for_friendlies = false;
    let mut b = Battle::new(s.clone()).unwrap();
    for _ in 0..20 {
        b.step();
    }
    assert_eq!(
        b.viewer_frame(&Viewer::AllSeeing).terrain_delta().revision,
        1
    );
    assert_eq!(
        Battle::new(s)
            .unwrap()
            .viewer_frame(&Viewer::AllSeeing)
            .terrain_delta()
            .revision,
        0
    );
}

#[test]
fn a_wrecked_mount_cannot_be_recrewed() {
    let pos = point(3.5, 4.5);
    for gun in ["mg-08", "canon-75", "fk-77"] {
        let mut s = fixture();
        s.emplaced_weapons.push(EmplacedWeaponPlacement {
            id: 1,
            definition_id: gun.into(),
            initial_faction: Some(0),
            assigned_group: None,
            position: pos,
            facing_rad: 0.,
            initial_state: MountStateKind::Emplaced,
            ammo_rounds: 10,
            ranged_in: None,
        });
        let mut mounts = MountSystem::new(&s, 2);
        mounts.damage_at(&shot(pos));
        let m = &mounts.mounts_for_test()[0];
        assert!(m.destroyed && m.gunner.is_none() && m.loaded_rounds + m.reserve_rounds == 0);
    }
}

#[test]
fn officer_request_is_logged_and_releases_a_held_battery_after_delay() {
    let mut s = fixture();
    s.map.battlefield.as_mut().unwrap().batteries[0].hold_for_orders = true;
    let order = OrderInput {
        target: OrderTarget::CommanderSelf,
        payload: OrderPayload::RequestFire {
            center: point(42., 19.),
        },
        plan: None,
    };
    assert!(Battle::new(s.clone()).unwrap().check_order(&order).is_err());
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    let mut b = Battle::new(s).unwrap();
    b.queue_order(order).unwrap();
    assert_eq!(b.order_log().len(), 1);
    for _ in 0..99 {
        b.step();
    }
    assert_eq!(
        b.viewer_frame(&Viewer::AllSeeing).terrain_delta().revision,
        0
    );
    b.step();
    assert_eq!(
        b.viewer_frame(&Viewer::AllSeeing).terrain_delta().revision,
        1
    );
}

#[test]
fn crew_fires_a_single_field_round_that_changes_the_ground() {
    for gun in ["canon-75", "fk-77"] {
        let mut s = fixture();
        s.map = ArenaMap::flat(245, 40);
        // Catch a round that grazes past its target. A shell leaving the map has no impact.
        s.map.obstacles.push(Obstacle {
            x: 190,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 6.,
        });
        let pos = point(20.5, 20.5);
        s.units = vec![
            hold_soldier(1, 0, "de-mg-crew-1914", pos, Some(1)),
            hold_soldier(2, 0, "de-mg-crew-1914", point(19.5, 21.3), Some(1)),
            hold_soldier(3, 1, "fr-infantry-1914", point(180.5, 20.5), None),
        ];
        s.units[2].doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
        s.groups.push(GroupDefinition {
            id: 1,
            name: "Field gun".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        });
        s.emplaced_weapons.push(EmplacedWeaponPlacement {
            id: 1,
            definition_id: gun.into(),
            initial_faction: Some(0),
            assigned_group: Some(1),
            position: pos,
            facing_rad: 0.,
            initial_state: MountStateKind::Emplaced,
            ammo_rounds: 1,
            ranged_in: None,
        });
        let mut b = Battle::new(s).unwrap();
        b.identify_all_for_test();
        for _ in 0..500 {
            b.step();
        }
        let snap = b.snapshot();
        let m = &snap.emplaced_weapons[0];
        assert_eq!(m.shots_fired, 1, "{gun}: {m:?}");
        assert_eq!(m.loaded_rounds, Some(0));
        assert_eq!(m.reserve_rounds, Some(0));
        assert_eq!(
            b.viewer_frame(&Viewer::AllSeeing)
                .terrain_delta()
                .craters
                .len(),
            1,
            "{gun}"
        );
    }
}

/// The burst the player sees is the one that harms: the published radius reaches the farthest man
/// hurt and nobody outside it is.
#[test]
fn a_shell_publishes_the_radius_within_which_it_harms() {
    for (shell, expected) in [(Shell::He, 7.), (Shell::Shrapnel, 12.)] {
        let mut s = fixture();
        s.map = ArenaMap::flat(80, 40);
        s.map.battlefield = Some(Battlefield {
            rooms: vec![],
            batteries: vec![Battery {
                gun: "canon-75".into(),
                rounds: 1,
                start_seconds: 1,
                interval_seconds: 5,
                shell,
                target: point(40., 20.),
                requested: true,
                ..Default::default()
            }],
        });
        s.units = (0..45)
            .map(|i| hold_soldier(i + 1, 0, "infantry", point(10.5 + f64::from(i), 20.5), None))
            .collect();
        s.units
            .push(hold_soldier(99, 1, "infantry", point(78.5, 38.5), None));
        // Only the shell may hurt anyone.
        for u in &mut s.units {
            u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
        }
        let mut b = Battle::new(s).unwrap();
        let burst = (0..40).find_map(|_| {
            b.step();
            let mut impacts = b.impacts_since(0).into_iter();
            impacts.find(|e| e.source == ImpactSource::Blast)
        });
        let burst = burst.expect("the shell bursts within two seconds");
        assert_eq!(burst.blast_radius, Some(expected), "{shell:?}");
        let mut farthest = 0f64;
        for u in &b.snapshot().units {
            let d = u.position.distance(burst.impact);
            if u.hp.is_some_and(|hp| hp < 100.) {
                assert!(d < expected, "{shell:?} hurt a man {d} m away");
                farthest = farthest.max(d);
            }
        }
        assert!(farthest > expected - 1.5, "{shell:?} reached {farthest} m");
    }
}
