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
fn round_stopped_by_wall_does_not_suppress_soldiers_behind_it() {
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
    assert_eq!(behind[1].morale.as_ref().unwrap().pending_suppression, 0.0);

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
