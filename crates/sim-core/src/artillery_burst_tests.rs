//! What a shell reaches and frightens, and what a battery shoots at (ADR 0034).
use super::{
    tests::{fixture, point, shot},
    *,
};
use crate::{terrain::TerrainCache, test_builders::hold_soldier, test_builders::scenario, Battle};

/// A man standing at `at` in the fixture's kind of world.
fn body_at(at: Point) -> (Point, crate::unit::Body) {
    let u = crate::unit::Unit::new(hold_soldier(9, 1, "infantry", at, None));
    (at, u.body())
}

#[test]
fn a_shell_on_a_wall_reaches_the_men_outside_it_and_not_those_behind_it() {
    let m = fixture().map;
    let cache = TerrainCache::new(&m);
    let reaches = |blast: Blast, at: Point| {
        let (p, body) = body_at(at);
        blast.reaches(cache.view(&m), p, body)
    };
    // Into the west face of the room's 3 m wall, from the west.
    let (face, short) = (point(30., 12.5), point(29.95, 12.5));
    let side_hit = Blast::shell(cache.view(&m), face, short, HE_BLAST_RADIUS_M);
    assert!(reaches(side_hit, point(27.5, 14.5)));
    assert!(!reaches(side_hit, point(33.5, 12.5)));
    // Down onto the top of the same wall: out to both sides, but not to a man right under it.
    let top = point(30.5, 12.5);
    let plunging = Blast::shell(cache.view(&m), top, top, HE_BLAST_RADIUS_M);
    assert!(reaches(plunging, point(25.5, 12.5)));
    assert!(reaches(plunging, point(35.5, 12.5)));
    assert!(!reaches(plunging, point(29.5, 12.5)));
}

#[test]
fn a_shell_on_any_face_of_a_house_damages_its_roof() {
    for at in [
        point(30., 12.5),
        point(37., 12.5),
        point(32.5, 10.),
        point(32.5, 17.),
    ] {
        let mut m = fixture().map;
        let mut d = TerrainDelta::default();
        deform(&mut m, &mut d, &[shot(at)], &mut vec![]);
        assert_eq!(d.roofs.len(), 1, "a shell at {at:?} spares the roof");
    }
}

/// The men a crew's shell reaches when it goes past its target into the wall behind him.
#[test]
fn a_field_gun_shell_that_hits_a_wall_hurts_the_men_in_front_of_it() {
    let mut s = fixture();
    s.map = ArenaMap::flat(245, 40);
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
    // Beside the shell's path, close enough to the wall to feel it burst there.
    let bystanders = 4..=9;
    for id in bystanders.clone() {
        let y = if id % 2 == 0 { 16.5 } else { 24.5 };
        let at = point(186.5 + f64::from((id - 4) / 2), y);
        s.units
            .push(hold_soldier(id, 1, "fr-infantry-1914", at, None));
    }
    for u in &mut s.units[2..] {
        u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
    }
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
        definition_id: "canon-75".into(),
        initial_faction: Some(0),
        assigned_group: Some(1),
        position: pos,
        facing_rad: 0.,
        initial_state: MountStateKind::Emplaced,
        ammo_rounds: 1,
        ranged_in: None,
    });
    let mut on_the_wall = 0;
    for seed in 1..=12 {
        s.seed = seed;
        let mut b = Battle::new(s.clone()).unwrap();
        b.identify_all_for_test();
        let burst = (0..500).find_map(|_| {
            b.step();
            let mut impacts = b.impacts_since(0).into_iter();
            impacts.find(|e| e.source == ImpactSource::Blast)
        });
        let Some(burst) = burst.filter(|e| (e.impact.x - 190.).abs() < 1e-6) else {
            continue;
        };
        on_the_wall += 1;
        let snapshot = b.snapshot();
        for u in snapshot
            .units
            .iter()
            .filter(|u| bystanders.contains(&u.id) && u.position.distance(burst.impact) < 6.)
        {
            let hurt = u.hp.is_some_and(|hp| hp < 100.);
            assert!(hurt, "seed {seed}: the wall shielded {} in the open", u.id);
        }
    }
    assert!(on_the_wall >= 3, "{on_the_wall} shells hit the wall");
}

#[test]
fn a_shell_frightens_men_beyond_the_reach_of_its_fragments() {
    for (kind, harm) in [(Shell::He, HE_BLAST_RADIUS_M), (Shell::Shrapnel, 12.)] {
        let mut s = fixture();
        s.map = ArenaMap::flat(200, 40);
        s.map.battlefield = Some(Battlefield {
            rooms: vec![],
            batteries: vec![Battery {
                gun: "canon-75".into(),
                rounds: 1,
                start_seconds: 1,
                interval_seconds: 5,
                shell: kind,
                target: point(20., 20.),
                requested: true,
                ..Default::default()
            }],
        });
        s.units = (0..60)
            .map(|i| {
                let at = point(10.5 + f64::from(i), 20.5);
                hold_soldier(i + 1, 0, "fr-infantry-1914", at, None)
            })
            .collect();
        s.units
            .push(hold_soldier(99, 1, "infantry", point(198.5, 38.5), None));
        for u in &mut s.units {
            u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
        }
        let mut b = Battle::new(s).unwrap();
        let burst = (0..40).find_map(|_| {
            b.step();
            let mut impacts = b.impacts_since(0).into_iter();
            impacts.find(|e| e.source == ImpactSource::Blast)
        });
        let burst = burst.expect("the shell bursts within two seconds").impact;
        b.step();
        let felt = |near: f64, far: f64| {
            let snapshot = b.snapshot();
            let men: Vec<_> = snapshot
                .units
                .iter()
                .filter(|u| u.id < 99 && (near..far).contains(&u.position.distance(burst)))
                .map(|u| u.morale.as_ref().map_or(0., |m| m.suppression))
                .collect();
            assert!(!men.is_empty());
            men.iter().sum::<f64>() / men.len() as f64
        };
        let (edge, beyond) = (felt(harm, harm + 4.), felt(harm * 3. + 1., harm * 3. + 6.));
        assert!(edge > 5., "{kind:?}: {edge} at the edge of the fragments");
        assert_eq!(beyond, 0., "{kind:?}");
    }
}

/// A battery with a man of its own at the far end of a field, and an enemy near its target whom he
/// can see only when no wall stands between them.
fn watched_target(wall: bool, enemy_x: f64) -> Battle {
    let mut m = ArenaMap::flat(150, 40);
    if wall {
        m.obstacles.push(Obstacle {
            x: 40,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 3.,
        });
    }
    m.battlefield = Some(Battlefield {
        rooms: vec![],
        batteries: vec![Battery {
            gun: "canon-75".into(),
            rounds: 2,
            start_seconds: 1,
            interval_seconds: 2,
            target: point(130., 20.),
            ..Default::default()
        }],
    });
    let mut s = scenario(
        m,
        vec![
            hold_soldier(1, 0, "fr-infantry-1914", point(20.5, 20.5), None),
            hold_soldier(2, 1, "de-infantry-1914", point(enemy_x, 20.5), None),
        ],
    );
    for u in &mut s.units {
        u.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
    }
    Battle::new(s).unwrap()
}

#[test]
fn a_battery_fires_only_at_an_enemy_its_side_sees_near_the_target() {
    for (wall, enemy_x, fires) in [
        (false, 100.5, true),
        (true, 100.5, false),
        (false, 80.5, false),
    ] {
        let mut b = watched_target(wall, enemy_x);
        for _ in 0..200 {
            b.step();
            if !wall {
                b.identify_all_for_test();
            }
        }
        let frame = b.viewer_frame(&Viewer::AllSeeing);
        let craters = &frame.terrain_delta().craters;
        assert_eq!(
            !craters.is_empty(),
            fires,
            "wall {wall}, enemy at {enemy_x}"
        );
        for cell in craters {
            let x = f64::from(cell % 150) + 0.5;
            assert!((x - enemy_x).abs() < 20., "a shell at x = {x}, not at him");
        }
    }
}

#[test]
fn a_shell_on_a_wall_is_felt_behind_it_at_half_strength() {
    let m = fixture().map;
    let cache = TerrainCache::new(&m);
    let felt = |from: Point, at: Point| {
        let mut units = vec![crate::unit::Unit::new(hold_soldier(
            9,
            1,
            "fr-infantry-1914",
            at,
            None,
        ))];
        let mut grid = crate::spatial::SpatialGrid::new(m.width, m.height);
        grid.rebuild(&units);
        let blast = Blast::shell(cache.view(&m), point(30., 12.5), from, HE_BLAST_RADIUS_M);
        morale::events::record_blast(&mut units, &grid, cache.view(&m), blast, 3., &mut vec![]);
        units[0].morale.as_ref().unwrap().pending_suppression
    };
    let short = point(29.95, 12.5);
    let (outside, inside) = (
        felt(short, point(26.5, 12.5)),
        felt(short, point(33.5, 12.5)),
    );
    assert!(outside > 20., "{outside}");
    assert!(
        (inside - outside / 2.).abs() < 1e-9,
        "{inside} against {outside}"
    );
}
