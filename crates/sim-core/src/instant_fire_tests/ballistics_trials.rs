//! Phase 9 two-term dispersion trials (ADR 0009): hit rate against range and partial cover for a
//! shooter at the fixed `marksmanship_moa`. Moved from `tests/ballistics.rs` in remediation PR 4a.

use crate::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn static_doctrine(engagement_distance: f64) -> Doctrine {
    Doctrine {
        engagement_distance,
        fallback_hp: 0.0,
        position_preference: PositionPreference::Balanced,
        route_preference: RoutePreference::Fastest,
        grenades: GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        },
        medical: MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        },
        out_of_ammo_behavior: OutOfAmmoBehavior::ContinueDoctrine,
        fire_while_moving: false,
        mission: Mission::Patrol,
        charge_distance: 0.0,
        bayonet: BayonetPolicy::OnCharge,
        max_shooters_per_target: 0,
        fire_at_suspected: false,
        formation: Formation::Loose,
        formation_spacing: 0.0,
        formation_over_cover: false,
        fire_discipline: FireDiscipline::AtWill,
        initiative: Initiative::High,
        deployment_inertia: 1.0,
        fire_tempo: Default::default(),
        tempo_latitude: Default::default(),
        // Ballistics trials measure shots between standing soldiers (ADR 0025 fire postures off).
        fire_posture: FirePosture::Standing,
        fire_while_rushing: true,
    }
}

fn armed_unit(id: u32, faction: u32, position: Point, doctrine: Doctrine) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "test-instant-infantry".into(),
        position,
        doctrine: doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    }
}

fn unarmed_unit(id: u32, faction: u32, position: Point, doctrine: Doctrine) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "test-instant-infantry".into(),
        position,
        doctrine: doctrine.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    }
}

fn single_shot_outcome(
    map: ArenaMap,
    units: Vec<UnitPlacement>,
    seed: u32,
) -> (Snapshot, Vec<ImpactEvent>) {
    let mut battle = Battle::new(Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    })
    .unwrap();
    // Step past the 20-tick first-decision stagger until the first shot or blast resolves.
    let mut impacts = Vec::new();
    for _ in 0..25 {
        battle.step();
        impacts = battle.impacts_since(0);
        if !impacts.is_empty() {
            break;
        }
    }
    let snap = battle.snapshot();
    (snap, impacts)
}

#[test]
fn hit_rate_falls_with_range_for_fixed_exposed_target() {
    let trials = 250u32;
    let measure_hits = |distance: f64| -> usize {
        let width = distance as u32 + 6;
        let mut hits = 0;
        for seed in 1..=trials {
            let map = ArenaMap::flat(width, 2);
            let units = vec![
                armed_unit(1, 0, pt(2.5, 1.0), static_doctrine(300.0)),
                unarmed_unit(2, 1, pt(2.5 + distance, 1.0), static_doctrine(300.0)),
            ];
            let (snap, impacts) = single_shot_outcome(map, units, seed);
            assert_eq!(snap.units[0].shots_fired, 1);
            assert_eq!(impacts.len(), 1);
            if impacts[0].kind == ImpactKind::Soldier && impacts[0].hit_unit_id == Some(2) {
                assert!(!impacts[0].friendly_fire);
                assert!(snap.units[1].hp.unwrap() < 100.0);
                hits += 1;
            }
        }
        hits
    };

    let hits_near = measure_hits(40.0);
    let hits_mid = measure_hits(120.0);
    let hits_far = measure_hits(240.0);
    assert!(
        hits_near > hits_mid + 40 && hits_mid > hits_far + 20,
        "expected monotonic range falloff across {trials} trials: 40m={hits_near}, 120m={hits_mid}, 240m={hits_far}"
    );
    assert!(
        hits_near as f64 / trials as f64 > 0.80,
        "expected high close-range accuracy at 40m, got {hits_near}/{trials}"
    );
    assert!(
        (hits_far as f64 / trials as f64) < 0.55 && hits_far > 15,
        "expected degraded but non-zero accuracy at 240m, got {hits_far}/{trials}"
    );
}

#[test]
fn partial_cover_lowers_hit_rate_and_records_wall_impacts() {
    let trials = 250u32;
    let mut open_hits = 0usize;
    let mut cover_hits = 0usize;
    let mut wall_impacts = 0usize;

    for seed in 1..=trials {
        let open_map = ArenaMap::flat(106, 3);
        let units = vec![
            armed_unit(1, 0, pt(2.5, 1.5), static_doctrine(150.0)),
            unarmed_unit(2, 1, pt(102.5, 1.5), static_doctrine(150.0)),
        ];
        let (_, open_impacts) = single_shot_outcome(open_map, units.clone(), seed);
        if open_impacts[0].kind == ImpactKind::Soldier {
            open_hits += 1;
        }

        let mut cover_map = ArenaMap::flat(106, 3);
        cover_map.obstacles.push(Obstacle {
            x: 101,
            y: 1,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
        let (_, cover_impacts) = single_shot_outcome(cover_map, units, seed);
        assert_eq!(cover_impacts.len(), 1);
        match cover_impacts[0].kind {
            ImpactKind::Soldier => cover_hits += 1,
            ImpactKind::Obstacle => {
                let p = cover_impacts[0].impact;
                assert!(
                    (100.99..=102.01).contains(&p.x) && (0.99..=2.01).contains(&p.y),
                    "wall impact should lie on obstacle footprint, got {p:?}"
                );
                wall_impacts += 1;
            }
            _ => {}
        }
    }

    assert!(
        cover_hits + 15 < open_hits,
        "expected partial cover to lower hit rate across {trials} trials: open={open_hits}, cover={cover_hits}"
    );
    assert!(
        wall_impacts >= 25,
        "expected substantial obstacle impacts on 0.9m cover wall, got {wall_impacts}/{trials}"
    );
}
