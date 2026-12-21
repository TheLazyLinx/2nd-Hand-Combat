//! Suppression inputs and dispersion modifiers (ADR 0014 §4, §7).

use super::*;

#[test]
fn near_miss_suppresses_bystander_but_hit_is_a_wound_not_a_near_miss() {
    let map = ArenaMap::flat(20, 10);
    let mut units = vec![
        Unit::new(soldier(1, 0, "infantry", pt(2.5, 5.0), None)),
        rifleman(2, 1, pt(10.5, 5.0)),
        rifleman(3, 1, pt(8.5, 5.8)),
    ];
    let (trace, near) = single_shot(&mut units, &map, pt(10.5, 5.0));
    assert_eq!(
        trace.hit_unit_idx,
        Some(1),
        "zero-dispersion round hits the aimed target"
    );
    assert!(
        near.iter().all(|n| n.unit_idx != 1),
        "the hit body is not also a near miss"
    );
    assert!(
        near.iter().any(|n| n.unit_idx == 2),
        "the bystander is a near miss"
    );
    assert_eq!(units[1].morale.as_ref().unwrap().pending_suppression, 0.0);
    assert!(units[2].morale.as_ref().unwrap().pending_suppression > 0.0);
}

#[test]
fn round_stopped_by_wall_reaches_soldiers_behind_it_only_as_a_strike() {
    let mut walled = ArenaMap::flat(20, 10);
    walled.obstacles.push(wall(8, 0, 1, 10));
    let open = ArenaMap::flat(20, 10);
    let place = || {
        vec![
            Unit::new(soldier(1, 0, "infantry", pt(2.5, 5.0), None)),
            rifleman(2, 1, pt(9.3, 5.3)),
        ]
    };

    let mut behind = place();
    let (trace, near) = single_shot(&mut behind, &walled, pt(14.5, 5.0));
    assert_eq!(trace.kind, ImpactKind::Obstacle);
    assert!(
        trace.impact.distance(behind[1].nav.position) < 1.5,
        "impact lands within radius"
    );
    assert!(
        near.is_empty(),
        "closest approach lies beyond the wall's stopping point"
    );
    // He hears and feels the strike on his cover (ADR 0014), but it never counts as a round
    // passing him.
    let m = behind[1].morale.as_ref().unwrap();
    assert!(m.pending_suppression > 0.0);
    assert!(m.pending_suppression <= m.spec.impact_suppression + 1e-9);

    let mut exposed = place();
    let (_, near) = single_shot(&mut exposed, &open, pt(14.5, 5.0));
    assert!(near.iter().any(|n| n.unit_idx == 1));
    assert!(exposed[1].morale.as_ref().unwrap().pending_suppression > 0.0);
}

/// Hit rate of `trials` dispersed shots at an exposed target 8 m away for a configured shooter.
fn hit_rate(configure: impl Fn(&mut Unit)) -> f64 {
    let map = ArenaMap::flat(20, 10);
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let mut units = vec![
        rifleman(1, 0, pt(2.5, 5.5)),
        Unit::new(soldier(2, 1, "infantry", pt(10.5, 5.5), None)),
    ];
    configure(&mut units[0]);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let weapon = weapon_spec(WEAPON_RIFLE);
    let sigma = dispersion::total_sigma_rad(
        weapon.dispersion_moa,
        units[0].def.marksmanship_moa,
        shooter_modifiers(&units[0], 1.0, 0),
    );
    let trials = 2_000;
    let mut hits = 0;
    let mut near = Vec::new();
    for seed in 0..trials {
        let mut rng = 1_000 + seed as u64;
        let trace = ballistics::trace_shot(
            &units,
            &spatial,
            terrain,
            ShotParams {
                shooter_idx: 0,
                aim_pos: units[1].nav.position,
                aim_height: 0.9,
                max_range: weapon.max_range,
                sigma_rad: sigma,
                suppression_pad: 0.0,
                ballistics: None,
                range_factor: 1.0,
            },
            &mut rng,
            &mut near,
        );
        if trace.hit_unit_idx == Some(1) {
            hits += 1;
        }
    }
    hits as f64 / trials as f64
}

#[test]
fn suppression_and_shaken_widen_dispersion_while_prone_tightens_it() {
    let steady = hit_rate(|_| {});
    let suppressed = hit_rate(|u| u.morale.as_mut().unwrap().suppression = 80.0);
    let shaken = hit_rate(|u| u.morale.as_mut().unwrap().band = crate::morale::Band::Shaken);
    let prone = hit_rate(|u| {
        u.morale.as_mut().unwrap().stance = Stance::Prone;
        u.def = crate::morale::posture_def(u.standing_def, Stance::Prone);
    });
    assert!(
        suppressed < steady - 0.05,
        "suppressed {suppressed} vs steady {steady}"
    );
    assert!(shaken < steady - 0.03, "shaken {shaken} vs steady {steady}");
    assert!(prone > steady + 0.03, "prone {prone} vs steady {steady}");
}

#[test]
fn legacy_unit_has_no_morale_and_unchanged_modifiers() {
    let u = Unit::new(soldier(1, 0, "test-dummy", pt(2.5, 2.5), None));
    assert!(u.morale.is_none());
    let m = shooter_modifiers(&u, 1.0, 0);
    assert_eq!(m.product(), 1.0);
    assert_eq!(crate::morale::cooldown_multiplier(&u), 1.0);
    assert_eq!(crate::morale::movement_factor(&u, 0), 1.0);
}

#[test]
fn rested_cover_steadies_aim_while_pinned_prone_loses_prone_bonus_and_moving_widens_spread() {
    let steady = hit_rate(|_| {});
    let rested = hit_rate(|u| {
        u.morale.as_mut().unwrap().in_cover = true;
    });
    let calm_prone = hit_rate(|u| {
        u.morale.as_mut().unwrap().stance = Stance::Prone;
        u.def = crate::morale::posture_def(u.standing_def, Stance::Prone);
    });
    let pinned_prone = hit_rate(|u| {
        let m = u.morale.as_mut().unwrap();
        m.stance = Stance::Prone;
        m.pinned = true;
        u.def = crate::morale::posture_def(u.standing_def, Stance::Prone);
    });
    // Use STANDARD_MORALE-backed infantry for rested cover (`0.75`) and moving rifle (`2.5`).
    let mut inf = Unit::new(soldier(1, 0, "infantry", pt(2.5, 5.5), None));
    inf.morale.as_mut().unwrap().in_cover = true;
    let inf_rested = shooter_modifiers(&inf, 1.0, 0).product();
    assert!(
        inf_rested < 0.80,
        "stationary unpinned infantry in cover should get rested-weapon bonus, got {inf_rested}"
    );
    let rifle_moving = weapon_spec(WEAPON_RIFLE).moving_fire_multiplier;
    assert!(
        rifle_moving > 1.5,
        "service rifle moving_fire_multiplier should penalize fire on the move, got {rifle_moving}"
    );
    assert_eq!(
        rested, steady,
        "TEST_MORALE_SPEC keeps rested_cover_aim_multiplier=1.0 for legacy small-arena tests"
    );
    assert!(
        pinned_prone < steady - 0.05 && pinned_prone < calm_prone - 0.08,
        "pinned prone must degrade aim instead of applying calm-prone bonus (pinned={pinned_prone:.3}, calm_prone={calm_prone:.3}, steady={steady:.3})"
    );
}

#[test]
fn low_wall_qualifies_as_in_cover_for_standing_infantry_against_standing_fire() {
    let mut map = ArenaMap::flat(40, 12);
    map.obstacles.push(Obstacle {
        x: 20,
        y: 0,
        width: 1,
        height: 12,
        height_metres: crate::definitions::LOW_OBSTACLE_HEIGHT,
    });
    let mut s = Scenario {
        seed: 7,
        time_limit: Some(30.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: pt(5.5, 6.0),
                    doctrine: DoctrineOverrides {
                        mission: Some(Mission::Hold),
                        engagement_distance: Some(5.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: pt(22.0, 6.0),
                    doctrine: DoctrineOverrides {
                        mission: Some(Mission::Hold),
                        engagement_distance: Some(5.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
        )
    };
    s.factions[0].doctrine.mission = Some(Mission::Hold);
    s.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut battle = Battle::new(s).unwrap();
    for _ in 0..3 {
        battle.step();
    }
    let defender = &battle.units_for_test()[1];
    assert!(
        defender.morale.as_ref().unwrap().in_cover,
        "standing infantry behind a 0.9 m low wall must register in_cover against standing fire"
    );
}

/// A field gun's shield (ADR 0034) between a man and the shooter takes most of the fear out of the
/// rounds it does not stop, whether they pass over him or strike the ground in front.
#[test]
fn a_man_behind_a_gun_shield_feels_little_of_the_fire_it_faces() {
    use crate::mounts::Plate;
    let map = ArenaMap::flat(20, 10);
    let felt = |facing_rad: Option<f64>, aim: Point, height: f64| {
        let man = pt(10.5, 5.0);
        let mut units = vec![
            Unit::new(soldier(1, 0, "infantry", pt(2.5, 5.0), None)),
            rifleman(2, 1, man),
        ];
        units[1].combat.gun_shield = facing_rad.map(|f| Plate::ahead_of(man, f));
        let (trace, _) = single_shot_at(&mut units, &map, aim, height);
        assert_eq!(trace.hit_unit_idx, None);
        units[1].morale.as_ref().unwrap().pending_suppression
    };
    let (west, east) = (Some(std::f64::consts::PI), Some(0.0));
    for (aim, height) in [(pt(10.5, 5.0), 2.4), (pt(9.5, 5.0), 0.0)] {
        let open = felt(None, aim, height);
        assert!(
            open > 0.0,
            "the round at {aim:?} frightens a man in the open"
        );
        let behind = felt(west, aim, height);
        assert!(
            (behind - open * Plate::FELT_SHARE).abs() < 1e-9,
            "{behind} of {open}"
        );
        assert_eq!(
            felt(east, aim, height),
            open,
            "a shield facing away is no help"
        );
    }
}
