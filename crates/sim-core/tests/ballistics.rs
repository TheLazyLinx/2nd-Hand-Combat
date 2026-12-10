//! End-to-end native simulation tests for Phase 9 two-term angular dispersion,
//! 3D traced shots, dispersed grenades, and bounded impact events (ADR 0009).

mod common;

use sim_core::*;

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
        definition_id: "infantry".into(),
        position,
        doctrine: doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    }
}

fn grenadier_unit(id: u32, faction: u32, position: Point, doctrine: Doctrine) -> UnitPlacement {
    let e = |item_id: &str, quantity: u32| LoadoutEntry {
        item_id: item_id.into(),
        quantity,
    };
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position,
        doctrine: doctrine.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline {
            entries: vec![
                e("rifle", 1),
                e("rifle-ammo", 60),
                e("bayonet", 1),
                e("frag-grenade", 2),
            ],
        }),
        ..Default::default()
    }
}

fn unarmed_unit(id: u32, faction: u32, position: Point, doctrine: Doctrine) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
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

#[test]
fn friendly_on_line_of_fire_can_be_hit_and_takes_weapon_damage() {
    let trials = 100u32;
    let mut friendly_hits = 0usize;
    let rifle_damage = catalog().weapons[0].damage;

    for seed in 1..=trials {
        let map = ArenaMap::flat(20, 8);
        let units = vec![
            armed_unit(1, 0, pt(2.5, 4.5), static_doctrine(12.0)),
            unarmed_unit(2, 0, pt(5.5, 4.5), static_doctrine(12.0)),
            unarmed_unit(3, 1, pt(10.5, 4.5), static_doctrine(12.0)),
        ];
        let (snap, impacts) = single_shot_outcome(map, units, seed);
        assert_eq!(snap.units[0].shots_fired, 1);
        assert_eq!(impacts.len(), 1);
        if impacts[0].kind == ImpactKind::Soldier && impacts[0].hit_unit_id == Some(2) {
            assert!(impacts[0].friendly_fire);
            // The friendly takes a full rifle hit: exact ADR 0023 §3 trauma for the zone struck.
            let wound = snap.units[1].vitals.as_ref().expect("infantry has wounds");
            common::assert_first_hit(100.0, wound, rifle_damage, &format!("seed {seed}"));
            assert_eq!(wound.condition, snap.units[1].hp.unwrap());
            assert_eq!(snap.units[2].hp.unwrap(), 100.0);
            friendly_hits += 1;
        }
    }

    assert!(
        friendly_hits > 60,
        "expected friendly soldier directly on line of fire to be hit frequently, got {friendly_hits}/{trials}"
    );
}

#[test]
fn vegetation_stops_some_rounds_and_lowers_hit_rate() {
    let trials = 250u32;
    let mut open_hits = 0usize;
    let mut woodland_hits = 0usize;
    let mut veg_stops = 0usize;
    let mut veg_stops_before_target = 0usize;

    for seed in 1..=trials {
        // Place target 10 m away (spotting cost in woodland = 30 <= 300 so observer sees target).
        let open_map = ArenaMap::flat(20, 8);
        let units = vec![
            armed_unit(1, 0, pt(2.5, 4.5), static_doctrine(20.0)),
            unarmed_unit(2, 1, pt(12.5, 4.5), static_doctrine(20.0)),
        ];
        let (_, open_impacts) = single_shot_outcome(open_map, units.clone(), seed);
        if open_impacts[0].kind == ImpactKind::Soldier {
            open_hits += 1;
        }

        let mut wood_map = ArenaMap::flat(20, 8);
        wood_map.surfaces.fill(Surface::Woodland);
        let (_, wood_impacts) = single_shot_outcome(wood_map, units, seed);
        assert_eq!(wood_impacts.len(), 1);
        match wood_impacts[0].kind {
            ImpactKind::Soldier => woodland_hits += 1,
            ImpactKind::Vegetation => {
                let p = wood_impacts[0].impact;
                assert!(
                    p.x >= 2.5 - 1e-6 && p.x <= 20.0 + 1e-6,
                    "vegetation stop should occur along the traced ray inside the map, got {p:?}"
                );
                if p.x <= 12.5 + 1e-6 {
                    veg_stops_before_target += 1;
                }
                veg_stops += 1;
            }
            _ => {}
        }
    }

    assert!(
        veg_stops >= 40 && veg_stops_before_target >= 40,
        "expected woodland canopy to stop rounds before target across {trials} trials, got total={veg_stops}, before_target={veg_stops_before_target}"
    );
    assert!(
        woodland_hits + 30 < open_hits,
        "expected vegetation to lower hit rate: open={open_hits}, woodland={woodland_hits}, veg_stops={veg_stops}"
    );
}

#[test]
fn wall_shields_soldier_from_dispersed_grenade_blast() {
    let trials = 80u32;
    let mut blasts = 0usize;
    let mut exposed_damaged = 0usize;
    let mut shielded_in_radius = 0usize;
    let mut shielded_damaged = 0usize;
    let mut landings = Vec::new();
    let shielded_pos = pt(8.26, 4.5);

    for seed in 1..=trials {
        let mut map = ArenaMap::flat(16, 10);
        // Full-height wall at x=7..8 separates target 2 (x=6.74) from shielded unit 3 (x=8.26),
        // respecting the 0.25 m obstacle clearance on both sides while keeping unit 3 within the
        // 1.5 m blast radius of landings near the wall face.
        map.obstacles.push(Obstacle {
            x: 7,
            y: 3,
            width: 1,
            height: 3,
            height_metres: 2.4,
        });
        let mut thrower_doc = static_doctrine(8.0);
        thrower_doc.grenades = GrenadeDoctrine {
            policy: GrenadePolicy::AnySafeTarget,
            max_distance: 6.0,
            min_enemies: 2,
            safety_margin: 0.25,
        };
        let units = vec![
            grenadier_unit(1, 0, pt(2.5, 4.5), thrower_doc),
            unarmed_unit(2, 1, pt(6.74, 4.5), static_doctrine(8.0)),
            unarmed_unit(3, 1, shielded_pos, static_doctrine(8.0)),
        ];
        let (snap, impacts) = single_shot_outcome(map, units, seed);
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].source, ImpactSource::Blast);
        assert_eq!(impacts[0].kind, ImpactKind::Blast);
        blasts += 1;
        let landing = impacts[0].impact;
        landings.push(landing);
        if (landing.x - shielded_pos.x).hypot(landing.y - shielded_pos.y) <= 1.5 {
            shielded_in_radius += 1;
        }
        if snap.units[1].hp.unwrap() < 100.0 {
            exposed_damaged += 1;
        }
        if snap.units[2].hp.unwrap() < 100.0 {
            shielded_damaged += 1;
        }
    }

    assert_eq!(blasts, trials as usize);
    assert!(
        exposed_damaged > 60,
        "expected unshielded target to take blast damage frequently, got {exposed_damaged}/{trials}"
    );
    assert!(
        shielded_in_radius >= 20,
        "expected many dispersed blasts to detonate within 1.5 m blast radius of shielded unit, got {shielded_in_radius}/{trials}"
    );
    assert_eq!(
        shielded_damaged, 0,
        "wall must shield soldier on the far side from blast fragments"
    );
    // Verify landings actually disperse rather than all hitting the exact aim point.
    let spread = landings
        .iter()
        .map(|p| (p.x - 6.74).hypot(p.y - 4.5))
        .fold(0.0_f64, f64::max);
    assert!(
        spread > 0.1,
        "expected dispersed grenade landings around aim point, max offset={spread}"
    );
}

#[test]
fn dispersed_grenade_can_cause_friendly_fire_near_safety_margin() {
    // Ally stands just outside BLAST_RADIUS + safety_margin (1.5 + 0.0 = 1.5 m -> at 1.65 m)
    // so the safety check on the aim point passes, while a dispersed throw toward the ally hits them.
    let mut ally_hits = 0usize;
    let trials = 120u32;
    for seed in 1..=trials {
        let map = ArenaMap::flat(16, 10);
        let mut thrower_doc = static_doctrine(8.0);
        thrower_doc.grenades = GrenadeDoctrine {
            policy: GrenadePolicy::AnySafeTarget,
            max_distance: 6.0,
            min_enemies: 2,
            safety_margin: 0.0,
        };
        let units = vec![
            grenadier_unit(1, 0, pt(2.5, 4.5), thrower_doc),
            unarmed_unit(2, 1, pt(7.5, 4.5), static_doctrine(8.0)),
            unarmed_unit(3, 0, pt(7.5, 6.15), static_doctrine(8.0)),
        ];
        let (snap, impacts) = single_shot_outcome(map, units, seed);
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].source, ImpactSource::Blast);
        if snap.units[2].hp.unwrap() < 100.0 {
            assert!(impacts[0].friendly_fire);
            ally_hits += 1;
        }
    }
    assert!(
        ally_hits > 10,
        "expected some dispersed throws near safety boundary to injure the ally, got {ally_hits}/{trials}"
    );
}

#[test]
fn same_seed_produces_identical_impacts_and_incremental_cursor_streams_cleanly() {
    let mut map = ArenaMap::flat(20, 10);
    map.obstacles.push(Obstacle {
        x: 9,
        y: 4,
        width: 1,
        height: 1,
        height_metres: 0.9,
    });
    let s = Scenario {
        map,
        seed: 7,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            armed_unit(1, 0, pt(4.5, 4.5), static_doctrine(12.0)),
            armed_unit(2, 1, pt(11.5, 4.5), static_doctrine(12.0)),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let mut a = Battle::new(s.clone()).unwrap();
    let mut b = Battle::new(s).unwrap();

    let mut all_a = Vec::new();
    let mut cursor = 0u32;
    let mut streamed_b = Vec::new();
    for step in 1..=120 {
        a.step();
        b.step();
        let snap_a = a.snapshot();
        let snap_b = b.snapshot();
        assert_eq!(snap_a, snap_b);
        for ev in snap_a.impacts {
            if ev.tick == snap_a.tick {
                all_a.push(ev);
            }
        }
        // Simulate 10 Hz Worker publishing every 2 ticks using `impacts_since`.
        if step % 2 == 0 || snap_b.result.is_some() {
            streamed_b.extend(b.impacts_since(cursor));
            cursor = snap_b.tick;
        }
        if snap_a.result.is_some() {
            break;
        }
    }
    assert!(
        !all_a.is_empty(),
        "expected battle to produce impact events"
    );
    assert_eq!(all_a, streamed_b);
}
