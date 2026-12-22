//! Native tests for physical combat noise and voice attenuation under fire (ADR 0021 Part A).

use super::*;
use crate::aim::{
    timing::{key_of, AimState},
    AimTarget, BeatenZoneSource,
};

/// The rifleman is already in action on his ordered beaten zone when the test starts: lined up
/// and aimed (ADR 0026 §1), so the din around him builds from the first ticks as it did before
/// aiming time existed.
fn already_firing_on_zone(u: &mut crate::unit::Unit) {
    let (center, radius) = u.combat.beaten_zone_order.expect("zone ordered");
    let zone = AimTarget::BeatenZone {
        center,
        radius,
        source: BeatenZoneSource::Order,
    };
    u.combat.aim = AimState {
        target: Some(key_of(zone, &[])),
        ..AimState::default()
    };
}
use crate::morale::noise::{
    self, BLAST_NOISE, BLAST_NOISE_RADIUS_M, MAX_VOICE_ATTENUATION, NOISE_DECAY_PER_SECOND,
    NOISE_RADIUS_M, SHOT_ORIGIN_NOISE,
};

fn hold_unit(
    id: u32,
    faction: u32,
    def: &str,
    p: Point,
    group: Option<u32>,
    armed: bool,
) -> UnitPlacement {
    let mut u = soldier(id, faction, def, p, group);
    u.doctrine.mission = Some(Mission::Hold);
    u.doctrine.engagement_distance = Some(250.0);
    if !armed {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    u
}

#[test]
fn effective_voice_range_attenuates_with_noise_and_decays_to_quiet() {
    let mut a = Unit::new(hold_unit(1, 0, "infantry", pt(5.0, 5.0), None, true));
    let mut b = Unit::new(hold_unit(2, 0, "infantry", pt(10.0, 5.0), None, true));

    // Quiet baseline equals exact def.voice_range (30.0 m).
    assert_eq!(noise::effective_voice_range(&a, &b), 30.0);

    // Moderate noise (50.0) on one unit attenuates the pair via max(a, b).
    a.local_noise = 50.0;
    let expected_mid = 30.0 * (1.0 - MAX_VOICE_ATTENUATION * 0.5);
    assert!((noise::effective_voice_range(&a, &b) - expected_mid).abs() < 1e-9);

    // Saturated noise (100.0) shrinks voice range to 35% (10.5 m).
    b.local_noise = 100.0;
    assert!((noise::effective_voice_range(&a, &b) - 10.5).abs() < 1e-9);

    // Single rifle shot at origin adds SHOT_ORIGIN_NOISE (12.0), never double-counting impact,
    // and decays back to 0.0 in ~0.60 s (12 ticks at 20/s).
    let map = ArenaMap::flat(80, 20);
    let mut units = vec![
        Unit::new(hold_unit(1, 0, "infantry", pt(5.0, 10.0), None, true)),
        Unit::new(hold_unit(2, 1, "infantry", pt(15.0, 10.0), None, false)),
    ];
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let mut scratch = Vec::new();
    noise::record_shot(
        &mut units,
        &spatial,
        pt(5.0, 10.0),
        pt(15.0, 10.0),
        ImpactKind::Soldier,
        &mut scratch,
    );
    // Shooter at d=0 gets max(origin=12.0, impact at 10 m = 6.0) = 12.0.
    assert!((units[0].local_noise - SHOT_ORIGIN_NOISE).abs() < 1e-9);
    // Target at 10 m from origin (origin noise 12*(1 - 10/40) = 9.0) vs d=0 impact (8.0) gets max = 9.0.
    let expected_target = SHOT_ORIGIN_NOISE * (1.0 - 10.0 / NOISE_RADIUS_M);
    assert!((units[1].local_noise - expected_target).abs() < 1e-9);

    let decay_ticks = (SHOT_ORIGIN_NOISE / (NOISE_DECAY_PER_SECOND * STEP)).ceil() as usize;
    for _ in 0..decay_ticks {
        noise::decay(&mut units);
    }
    assert_eq!(units[0].local_noise, 0.0);

    // Grenade blast adds BLAST_NOISE within BLAST_NOISE_RADIUS_M (60 m).
    noise::record_blast(&mut units, &spatial, pt(5.0, 10.0), &mut scratch);
    assert!((units[0].local_noise - BLAST_NOISE).abs() < 1e-9);
    let expected_blast_10m = BLAST_NOISE * (1.0 - 10.0 / BLAST_NOISE_RADIUS_M);
    assert!((units[1].local_noise - expected_blast_10m).abs() < 1e-9);
}

#[test]
fn intense_nearby_gunfire_blocks_borderline_contact_sharing_compared_to_quiet_control() {
    // Observer 1 at (15.5, 10.5) sees enemy 10 at (38.0, 10.5), who is over 25 m from the riflemen
    // making the noise, so he does not draw their fire off their ordered zone (ADR 0019).
    // Teammate 2 sits behind a solid wall at (15.5, 36.5) — 26.0 m south of observer 1
    // (inside quiet 30.0 m voice_range, outside attenuated range whenever local_noise > 21).
    let run = |with_gunfire: bool| -> (bool, f64) {
        let mut map = ArenaMap::flat(200, 44);
        map.obstacles.push(wall(20, 20, 1, 24));
        let mut units = vec![
            hold_unit(1, 0, "infantry", pt(15.5, 10.5), Some(1), false),
            hold_unit(2, 0, "infantry", pt(15.5, 36.5), Some(1), false),
            hold_unit(10, 1, "infantry", pt(38.0, 10.5), None, false),
        ];
        if with_gunfire {
            // Single rank of 20 riflemen 3 m west of observer 1 firing due west into an empty
            // backstop (zero friendlies downrange -> zero friendly-fire reticence), sustaining
            // continuous muzzle-blast noise across all sharing ticks.
            for k in 0..20_u32 {
                units.push(hold_unit(
                    20 + k,
                    0,
                    "de-infantry-1914",
                    pt(12.5, 2.0 + k as f64),
                    None,
                    true,
                ));
            }
        }
        let mut battle = Battle::new(scenario(
            map,
            19,
            vec![GroupDefinition {
                id: 1,
                name: "Scout Pair".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            units,
        ))
        .unwrap();
        if with_gunfire {
            let mut n = 0_u32;
            for u in battle.units_mut_for_test().iter_mut() {
                if u.placement.id >= 20 && u.placement.id < 40 {
                    u.combat.beaten_zone_order = Some((pt(1.0, u.nav.position.y), 0.5));
                    already_firing_on_zone(u);
                    u.combat.set_attack_cooldown((n * 3) % 60);
                    // Stand to fire, so no fire-posture change (ADR 0025) breaks the stagger.
                    u.doctrine.fire_posture = FirePosture::Standing;
                    n += 1;
                }
            }
        }
        let mut min_noise_on_dispatch = f64::INFINITY;
        for _ in 0..80 {
            battle.step();
            if (u64::from(battle.tick()) + 1).is_multiple_of(20) {
                min_noise_on_dispatch =
                    min_noise_on_dispatch.min(unit_by_id(&battle, 1).local_noise);
            }
        }
        let heard_report = unit_by_id(&battle, 2)
            .perception
            .threats()
            .iter()
            .any(|m| m.id == 10 && m.source == ContactSource::Reported);
        (heard_report, min_noise_on_dispatch)
    };

    let (quiet_heard, quiet_noise) = run(false);
    let (noisy_heard, noisy_noise) = run(true);
    assert_eq!(quiet_noise, 0.0);
    assert!(
        quiet_heard,
        "quiet control at 22 m (< 30 m voice_range) must relay enemy 10"
    );
    assert!(
        noisy_noise >= 50.0,
        "sustained nearby gunfire must keep observer local_noise >= 50 on dispatch ticks, got {noisy_noise:.1}"
    );
    assert!(
        !noisy_heard,
        "intense gunfire (min dispatch noise {noisy_noise:.1}) must attenuate voice range below 22 m and block relay"
    );
}

#[test]
fn intense_gunfire_attenuates_leadership_aura_at_borderline_distance() {
    // Compare two battles with identical enemy fire and identical surrounding muzzle-blast noise:
    // - Close leader at 4.0 m stays inside attenuated voice range even at noise=100 (10.5 m).
    // - Borderline leader at 24.0 m is inside quiet 30.0 m voice range, but loses voice aura
    //   when surrounding gunfire drives unit 2's local_noise above 50!
    let run_final_morale = |leader_y: f64| -> (f64, f64) {
        let mut map = ArenaMap::flat(220, 44);
        // Wall shields BOTH the close (y=14.5) and borderline (y=34.5) leader positions from enemy
        // sight/fire so enemy targeting and gunfire noise stay identical between both runs.
        map.obstacles.push(wall(17, 13, 1, 31));
        let mut units = vec![
            hold_unit(1, 0, "fr-officer-1914", pt(15.5, leader_y), Some(1), false),
            hold_unit(2, 0, "fr-infantry-1914", pt(15.5, 10.5), Some(1), false),
        ];
        // Single rank of 20 friendly riflemen 3 m west of unit 2 firing due west into an empty
        // backstop (clear downrange corridor) sustains heavy local gunfire noise around unit 2
        // without altering group 1 leadership.
        for k in 0..20_u32 {
            units.push(hold_unit(
                10 + k,
                0,
                "de-infantry-1914",
                pt(12.5, 2.0 + k as f64),
                None,
                true,
            ));
        }
        // Enemy riflemen at 185 m apply sustained suppression onto unit 2 (and nearby men). They
        // fire `rapid` (ADR 0026 §3): suppressing fire, which rarely wounds at that range, so a
        // hit does not swamp the leadership comparison.
        for k in 0..12_u32 {
            let mut enemy = hold_unit(
                40 + k,
                1,
                "de-infantry-1914",
                pt(200.5, 4.0 + k as f64 * 1.5),
                None,
                true,
            );
            enemy.doctrine.fire_tempo = Some(FireTempo::Rapid);
            enemy.doctrine.tempo_latitude = Some(TempoLatitude::Strict);
            units.push(enemy);
        }
        let mut battle = Battle::new(scenario(
            map,
            11,
            vec![GroupDefinition {
                id: 1,
                name: "Section".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            units,
        ))
        .unwrap();
        // The enemy riflemen know their targets from the opening, so the suppression they lay down
        // spans the whole window rather than starting after identification at 185 m
        // (`recognition.rs`).
        battle.identify_all_for_test();
        let mut n = 0_u32;
        for u in battle.units_mut_for_test().iter_mut() {
            if u.placement.id >= 10 && u.placement.id < 30 {
                u.combat.beaten_zone_order = Some((pt(1.0, u.nav.position.y), 0.5));
                already_firing_on_zone(u);
                u.combat.set_attack_cooldown((n * 3) % 60);
                // Stand to fire, so no fire-posture change (ADR 0025) breaks the stagger.
                u.doctrine.fire_posture = FirePosture::Standing;
                n += 1;
            }
        }
        let mut peak_noise = 0.0_f64;
        for _ in 0..160 {
            battle.step();
            peak_noise = peak_noise.max(unit_by_id(&battle, 2).local_noise);
            if unit_by_id(&battle, 2).vitals.hp <= 0.0 {
                break;
            }
        }
        (morale_of(&battle, 2).morale, peak_noise)
    };

    let (close_morale, close_noise) = run_final_morale(14.5); // 4 m away
    let (far_morale, far_noise) = run_final_morale(34.5); // 24 m away
    assert!(
        close_noise >= 50.0 && far_noise >= 50.0,
        "both setups must experience heavy combat noise in the 50-100 band ({close_noise:.1}, {far_noise:.1})"
    );
    assert!(
        close_morale > far_morale + 0.5,
        "close leader (morale {close_morale:.2}) must retain leadership aura better than borderline 24 m leader under fire ({far_morale:.2})"
    );
}

#[test]
fn combat_noise_never_reads_unseen_enemies_and_preserves_viewer_invariance() {
    let make = |hidden_x: u32| {
        let mut map = ArenaMap::flat(120, 30);
        box_around(&mut map, hidden_x, 26);
        Battle::new(scenario(
            map,
            29,
            vec![GroupDefinition {
                id: 1,
                name: "Line".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            vec![
                hold_unit(1, 0, "fr-infantry-1914", pt(10.5, 10.5), Some(1), true),
                hold_unit(2, 0, "fr-infantry-1914", pt(10.5, 13.5), Some(1), true),
                hold_unit(10, 1, "de-infantry-1914", pt(90.5, 10.5), None, true),
                hold_unit(
                    11,
                    1,
                    "de-infantry-1914",
                    pt(hidden_x as f64 + 0.5, 26.5),
                    None,
                    true,
                ),
            ],
        ))
        .unwrap()
    };

    let mut a = make(30);
    let mut b = make(110);
    let mut b_viewed = make(110);
    let viewers = [
        Viewer::AllSeeing,
        Viewer::Faction { faction_id: 0 },
        Viewer::Faction { faction_id: 1 },
        Viewer::Group { group_id: 1 },
    ];
    let mut saw_noise = false;
    for step in 0..200 {
        a.step();
        b.step();
        b_viewed.step();
        let _ = b_viewed.snapshot_for_viewer(&viewers[step % viewers.len()]);
        let na = unit_by_id(&a, 1).local_noise;
        let nb = unit_by_id(&b, 1).local_noise;
        saw_noise |= na > 0.0;
        assert_eq!(na, nb, "local_noise diverged at tick {}", a.tick());
        // Faction 0's observable view (units 1, 2, 10) must be bit-identical regardless of where
        // hidden enemy 11 is boxed.
        assert_eq!(
            a.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 }),
            b.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 }),
            "no-leak view diverged at tick {}",
            a.tick()
        );
        // Viewer queries on `b_viewed` must leave full battle state bit-identical to `b`.
        assert_eq!(
            b.snapshot(),
            b_viewed.snapshot(),
            "viewer invariance diverged at tick {}",
            b.tick()
        );
        if a.is_finished() {
            break;
        }
    }
    assert!(saw_noise, "active exchange must generate combat noise");
}
