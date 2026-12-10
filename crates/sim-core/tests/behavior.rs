mod common;

use sim_core::*;
fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}
fn obstacle(x: u32, y: u32, height_metres: f64) -> Obstacle {
    Obstacle {
        x,
        y,
        width: 1,
        height: 1,
        height_metres,
    }
}
fn scenario(a: Point, b: Point) -> Scenario {
    let map = ArenaMap::flat(32, 20);
    Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            UnitPlacement {
                id: 1,
                faction: 0,
                definition_id: "infantry".into(),
                position: a,
                doctrine: Doctrine {
                    engagement_distance: 8.0,
                    fallback_hp: 0.0,
                    position_preference: PositionPreference::Balanced,
                    route_preference: RoutePreference::Fastest,
                    grenades: Default::default(),
                    medical: Default::default(),
                    out_of_ammo_behavior: Default::default(),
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
                    fire_posture: FirePosture::Auto,
                    fire_while_rushing: true,
                }
                .into(),
                group: None,
                loadout: None,
                ..Default::default()
            },
            UnitPlacement {
                id: 2,
                faction: 1,
                definition_id: "infantry".into(),
                position: b,
                doctrine: Doctrine {
                    engagement_distance: 8.0,
                    fallback_hp: 0.0,
                    position_preference: PositionPreference::Balanced,
                    route_preference: RoutePreference::Fastest,
                    grenades: Default::default(),
                    medical: Default::default(),
                    out_of_ammo_behavior: Default::default(),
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
                    fire_posture: FirePosture::Auto,
                    fire_while_rushing: true,
                }
                .into(),
                group: None,
                loadout: None,
                ..Default::default()
            },
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    }
}
fn run(b: &mut Battle, n: usize) {
    for _ in 0..n {
        b.step();
    }
}
fn run_until(
    b: &mut Battle,
    max_steps: usize,
    mut predicate: impl FnMut(&Snapshot) -> bool,
) -> bool {
    for _ in 0..max_steps {
        b.step();
        if predicate(&b.snapshot()) {
            return true;
        }
    }
    false
}
#[test]
fn placement_validation_and_empty_setup() {
    let mut s = scenario(p(2.5, 2.5), p(2.5, 2.5));
    assert!(!validate_scenario(&s, true).valid);
    s.units.clear();
    assert!(validate_scenario(&s, false).valid);
    assert!(!validate_scenario(&s, true).valid);
    s.units.push(UnitPlacement {
        id: 3,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(5.5, 5.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    s.map.obstacles.push(obstacle(5, 5, 2.4));
    assert!(!validate_scenario(&s, false).valid);
}
#[test]
fn sight_is_blocked_and_not_shared() {
    let mut s = scenario(p(3.5, 5.5), p(7.5, 5.5));
    s.map.obstacles.push(obstacle(5, 5, 2.4));
    s.units.push(UnitPlacement {
        id: 3,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(6.5, 7.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let mut b = Battle::new(s).unwrap();
    b.step();
    let snap = b.snapshot();
    assert_eq!(snap.units[0].target_id, None);
    assert_eq!(snap.units[2].target_id, Some(2));
}
#[test]
fn doctrine_changes_firing_position() {
    let mut s = scenario(p(3.5, 10.5), p(25.5, 10.5));
    // Unarmed holding target isolates the shooter's engagement-distance advance.
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    s.units[1].doctrine.mission = Some(Mission::Hold);
    let mut long = s.clone();
    long.units[0].doctrine.engagement_distance = Some(25.0);
    let mut short = s;
    short.units[0].doctrine.engagement_distance = Some(10.0);
    let mut a = Battle::new(long).unwrap();
    let mut b = Battle::new(short).unwrap();
    let first_shot_x = |battle: &mut Battle| -> Option<f64> {
        let mut x = None;
        run_until(battle, 400, |snap| {
            if snap.units[0].shots_fired > 0 {
                x = Some(snap.units[0].position.x);
                true
            } else {
                false
            }
        });
        x
    };
    let long_x = first_shot_x(&mut a).expect("long-range unit fires within 400 ticks");
    let short_x = first_shot_x(&mut b).expect("short-range unit fires within 400 ticks");
    assert!(short_x > long_x + 5.0, "short_x={short_x} long_x={long_x}");
}
#[test]
fn same_seed_repeats_and_timeout_is_reported() {
    let mut s = scenario(p(1.5, 1.5), p(30.5, 18.5));
    s.time_limit = Some(1.0);
    let mut a = Battle::new(s.clone()).unwrap();
    let mut b = Battle::new(s).unwrap();
    run(&mut a, 25);
    run(&mut b, 25);
    assert_eq!(a.snapshot(), b.snapshot());
    assert_eq!(a.snapshot().result.unwrap().reason, ResultReason::Timeout);
}
#[test]
fn cover_changes_hit_probability_without_reducing_hit_damage() {
    let mut s = scenario(p(3.5, 3.5), p(7.5, 3.5));
    s.map.obstacles.push(obstacle(6, 3, 0.9));
    let rifle_damage = catalog().weapons[0].damage;
    let mut b = Battle::new(s).unwrap();
    let mut previous = b.snapshot();
    let mut hit = false;
    for _ in 0..400 {
        b.step();
        let next = b.snapshot();
        for (before, after) in previous.units.iter().zip(&next.units) {
            let (Some(wb), Some(wa)) = (before.vitals.as_ref(), after.vitals.as_ref()) else {
                panic!("infantry carries the wound model");
            };
            if wb.last_hit_zone.is_some() {
                continue;
            }
            if wa.last_hit_zone.is_none() {
                // Cover never deals chip damage: an unhit soldier keeps his condition.
                assert_eq!(
                    after.hp, before.hp,
                    "unit {} lost condition unhit",
                    after.id
                );
                continue;
            }
            // The 0.9 m wall hides the limb zone, and a round that clears it lands with the full,
            // unattenuated ADR 0023 §3 trauma of the torso or head it strikes.
            let zone = common::assert_first_hit(before.hp.unwrap(), wa, rifle_damage, "over cover");
            assert!(
                matches!(zone, HitZone::Torso | HitZone::Head),
                "a 0.9 m wall must stop limb hits, got {zone:?}"
            );
            hit = true;
        }
        previous = next;
        if previous.result.is_some() {
            break;
        }
    }
    assert!(hit);
}
#[test]
fn low_hp_doctrine_causes_fallback() {
    let mut s = scenario(p(8.5, 10.5), p(18.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 40, |snap| {
        snap.units[0].behavior == Behavior::FallingBack && snap.units[0].position.x < 8.5
    }));
}
#[test]
fn patrol_routes_around_wall_without_crossing_it() {
    let mut s = scenario(p(3.5, 4.5), p(28.5, 18.5));
    s.map.obstacles = (1..7).map(|y| obstacle(5, y, 2.4)).collect();
    s.map.patrol = vec![p(8.5, 4.5)];
    let mut b = Battle::new(s).unwrap();
    let cleared_wall = run_until(&mut b, 240, |snap| {
        let q = snap.units[0].position;
        for y in 1..7 {
            let cx = q.x.clamp(5.0, 6.0);
            let cy = q.y.clamp(y as f64, y as f64 + 1.0);
            assert!((q.x - cx).powi(2) + (q.y - cy).powi(2) >= 0.25_f64.powi(2) - 1e-9);
        }
        q.x > 6.25
    });
    assert!(
        cleared_wall,
        "unit did not clear wall within 240 ticks: {:?}",
        b.snapshot().units[0].position
    );
}
#[test]
fn fallback_uses_safer_cover_before_an_ally() {
    let mut s = scenario(p(8.5, 10.5), p(12.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    s.map.obstacles.push(obstacle(5, 8, 2.4));
    s.units.push(UnitPlacement {
        id: 3,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(5.5, 12.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let mut b = Battle::new(s).unwrap();
    // A solid obstacle requires routing around its footprint before reaching protection.
    assert!(
        run_until(&mut b, 80, |snap| {
            let q = snap.units[0].position;
            q.x < 8.5 && q.y < 10.5
        }),
        "fallback position: {:?}",
        b.snapshot().units[0].position
    );
}
#[test]
fn no_known_threat_means_low_hp_unit_defends() {
    let mut s = scenario(p(2.5, 2.5), p(29.5, 17.5));
    // Full wall hides the distant enemy so unit 0 truly has no known threat.
    s.map.obstacles.push(Obstacle {
        x: 15,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 2.5,
    });
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.map.patrol = vec![p(10.5, 2.5)];
    let mut b = Battle::new(s).unwrap();
    run(&mut b, 25);
    let u = &b.snapshot().units[0];
    assert_eq!(u.behavior, Behavior::Defending);
    assert_eq!(u.position, p(2.5, 2.5));
}
#[test]
fn malformed_terrain_is_rejected_without_panicking() {
    let mut s = scenario(p(2.5, 2.5), p(5.5, 5.5));
    s.map.elevations[0] = f64::NAN;
    assert!(!validate_scenario(&s, true).valid);
}

#[test]
fn combat_reports_elimination_and_casualties() {
    let mut s = scenario(p(3.5, 3.5), p(7.5, 3.5));
    s.seed = 2;
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 1000, |snap| snap.result.is_some()));
    let result = b.snapshot().result.unwrap();
    assert_eq!(result.reason, ResultReason::Elimination);
    assert!(result.winner.is_some());
    assert_eq!(result.factions.iter().map(|f| f.casualties).sum::<u32>(), 1);
}
#[test]
fn fallback_can_fire_at_a_visible_enemy() {
    let mut s = scenario(p(8.5, 10.5), p(18.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Default fire_while_moving is off: falling back does not fire while moving.
    let mut off = Battle::new(s.clone()).unwrap();
    run(&mut off, 20);
    assert_eq!(off.snapshot().units[0].behavior, Behavior::FallingBack);
    assert_eq!(off.snapshot().units[0].shots_fired, 0);

    // Explicitly enabling fire_while_moving allows firing while falling back.
    s.units[0].doctrine.fire_while_moving = Some(true);
    let mut on = Battle::new(s).unwrap();
    run(&mut on, 20);
    assert_eq!(on.snapshot().units[0].behavior, Behavior::FallingBack);
    assert_eq!(on.snapshot().units[0].shots_fired, 1);
}
#[test]
fn fallback_moves_toward_safer_ally_when_no_cover() {
    let mut s = scenario(p(8.5, 10.5), p(12.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units.push(UnitPlacement {
        id: 3,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(5.5, 12.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 30, |snap| {
        let q = snap.units[0].position;
        q.x < 8.5 && q.y > 10.5
    }));
}
#[test]
fn fallback_holds_when_no_safer_position_exists() {
    let mut s = scenario(p(2.5, 2.5), p(10.5, 2.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Low 0.9 m ring traps unit 0 in its cell with no reachable fallback while keeping line of sight/fire.
    s.map.obstacles = vec![
        obstacle(1, 2, 0.9),
        obstacle(3, 2, 0.9),
        obstacle(2, 1, 0.9),
        obstacle(2, 3, 0.9),
    ];
    let mut b = Battle::new(s).unwrap();
    run(&mut b, 20);
    assert_eq!(b.snapshot().units[0].behavior, Behavior::Defending);
    assert_eq!(b.snapshot().units[0].position, p(2.5, 2.5));
    assert_eq!(b.snapshot().units[0].shots_fired, 1);
}
#[test]
fn engagement_moves_to_nearby_cover() {
    let mut s = scenario(p(8.5, 10.5), p(13.5, 10.5));
    s.units[0].doctrine.position_preference = Some(PositionPreference::Cover);
    s.map.obstacles.push(obstacle(9, 8, 0.9));
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 40, |snap| snap.units[0].position.y < 10.5));
}
#[test]
fn fallback_skips_unreachable_cover_for_safer_ally() {
    let mut s = scenario(p(8.5, 10.5), p(18.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Closed corner pocket at (0, 0) has cover inside but zero reachable cells behind it.
    s.map.obstacles = vec![
        obstacle(1, 0, 2.4),
        obstacle(0, 1, 2.4),
        obstacle(1, 1, 2.4),
    ];
    s.units.push(UnitPlacement {
        id: 3,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(5.5, 12.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 40, |snap| {
        let q = snap.units[0].position;
        q.x < 8.5 && q.y > 10.5
    }));
}

#[test]
fn fallback_finds_an_alternative_when_direct_retreat_is_blocked() {
    let mut s = scenario(p(8.5, 10.5), p(12.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.map.obstacles.push(obstacle(4, 10, 2.4));
    let mut b = Battle::new(s).unwrap();
    assert!(run_until(&mut b, 30, |snap| {
        let unit = &snap.units[0];
        unit.behavior == Behavior::FallingBack
            && (unit.position.x - 8.5).abs() + (unit.position.y - 10.5).abs() > 0.1
    }));
}

#[test]
fn seeded_combat_reproduces_every_snapshot_through_result() {
    let s = scenario(p(3.5, 3.5), p(7.5, 3.5));
    let mut a = Battle::new(s.clone()).unwrap();
    let mut b = Battle::new(s).unwrap();
    let mut shots = false;
    let mut hits = false;
    let mut finished = false;
    for _ in 0..1000 {
        a.step();
        b.step();
        let actual = a.snapshot();
        assert_eq!(actual, b.snapshot());
        shots |= actual.units.iter().any(|u| u.shots_fired > 0);
        hits |= actual
            .units
            .iter()
            .any(|u| u.hp.unwrap() < catalog().units[0].max_hp);
        if actual.result.is_some() {
            finished = true;
            break;
        }
    }
    assert!(shots && hits && finished);
}
#[test]
fn rejects_nonfinite_position() {
    let mut s = scenario(p(2.5, 2.5), p(8.5, 2.5));
    s.units[0].position.x = f64::NAN;
    assert!(!validate_scenario(&s, true).valid);
    assert!(Battle::new(s).is_err());
}
#[test]
fn rejects_nonfinite_doctrine() {
    let mut s = scenario(p(2.5, 2.5), p(8.5, 2.5));
    s.units[0].doctrine.engagement_distance = Some(f64::NAN);
    assert!(!validate_scenario(&s, true).valid);
    s.units[0].doctrine.engagement_distance = Some(8.0);
    s.units[0].doctrine.fallback_hp = Some(f64::NAN);
    assert!(!validate_scenario(&s, true).valid);
}
#[test]
fn rejects_unknown_unit_definition() {
    let mut s = scenario(p(2.5, 2.5), p(8.5, 2.5));
    s.units[0].definition_id = "unknown".into();
    assert!(!validate_scenario(&s, true).valid);
    assert!(Battle::new(s).is_err());
}
#[test]
fn rejects_duplicate_unit_ids() {
    let mut s = scenario(p(2.5, 2.5), p(8.5, 2.5));
    s.units[1].id = s.units[0].id;
    assert!(!validate_scenario(&s, true).valid);
    assert!(Battle::new(s).is_err());
}
#[test]
fn rejects_more_than_the_skirmish_cap_per_faction() {
    let mut s = scenario(p(2.5, 2.5), p(25.5, 2.5));
    for k in 0..SKIRMISH_MAX_PER_FACTION {
        let mut u = s.units[0].clone();
        u.id = k + 3;
        u.position = p(1.5 + (k % 20) as f64, 5.5 + (k / 20) as f64);
        s.units.push(u);
    }
    // Skirmish mode enforces the per-faction cap; core engine permits larger battles.
    assert!(!validate_skirmish_scenario(&s, true).valid);
    assert!(validate_scenario(&s, true).valid);
    assert!(Battle::new(s).is_ok());
}
#[test]
fn sight_includes_fourteen_units_but_not_beyond() {
    // Normalized infantry spots up to 300.0 m in open ground and not beyond; step 10 ticks to
    // cover the staggered far-sight refresh cadence (sight_far_refresh_ticks = 10, ADR 0016 §7).
    let mut inside_s = scenario(p(2.5, 5.5), p(302.5, 5.5));
    inside_s.map = ArenaMap::flat(320, 12);
    let mut outside_s = scenario(p(2.5, 5.5), p(302.501, 5.5));
    outside_s.map = ArenaMap::flat(320, 12);
    let mut inside = Battle::new(inside_s).unwrap();
    let mut outside = Battle::new(outside_s).unwrap();
    run(&mut inside, 10);
    run(&mut outside, 10);
    assert_eq!(inside.snapshot().units[0].target_id, Some(2));
    assert_eq!(outside.snapshot().units[0].target_id, None);
}

#[test]
fn every_terrain_preset_repeats_snapshots_and_restores_the_same_start() {
    for preset in catalog().maps {
        let mut s = scenario(p(30.5, 38.5), p(96.5, 38.5));
        s.map = preset.map;
        s.time_limit = Some(3.0);
        s.units[0].doctrine.route_preference = Some(RoutePreference::Protected);
        let mut a = Battle::new(s.clone()).unwrap();
        let initial = a.snapshot();
        let mut b = Battle::new(s.clone()).unwrap();
        let mut moved = false;
        for _ in 0..65 {
            a.step();
            b.step();
            assert_eq!(a.snapshot(), b.snapshot(), "{}", preset.name);
            moved |= a.snapshot().units[0].position != initial.units[0].position;
        }
        assert!(moved, "{} did not move", preset.name);
        assert_eq!(a.snapshot().result.unwrap().reason, ResultReason::Timeout);
        assert_eq!(Battle::new(s).unwrap().snapshot(), initial);
    }
}

#[test]
fn three_faction_battle_continues_until_no_hostile_pair_survives_and_lists_all_factions() {
    let mut s = scenario(p(4.5, 5.5), p(8.5, 5.5));
    s.factions.push(FactionDefinition {
        id: 2,
        name: "East".into(),
        color: 0x5d6e37,
        patrol_direction: PatrolDirection::Forward,
        doctrine: DoctrineOverrides::default(),
    });
    s.units.push(UnitPlacement {
        id: 3,
        faction: 2,
        definition_id: "infantry".into(),
        position: p(6.5, 8.5),
        doctrine: s.units[0].doctrine.clone(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let mut battle = Battle::new(s).unwrap();
    let mut saw_two_alive_continuing = false;
    let finished = run_until(&mut battle, 2000, |snap| {
        let alive_factions = snap
            .units
            .iter()
            .filter(|u| u.hp.unwrap() > 0.0 && u.behavior != Behavior::Incapacitated)
            .count();
        if alive_factions == 2 && snap.result.is_none() {
            saw_two_alive_continuing = true;
        }
        snap.result.is_some()
    });
    assert!(finished, "3-faction battle should reach elimination");
    assert!(
        saw_two_alive_continuing,
        "battle must continue while two hostile factions remain alive"
    );
    let result = battle.snapshot().result.unwrap();
    assert_eq!(result.factions.len(), 3);
    assert!(matches!(
        result.reason,
        ResultReason::Elimination | ResultReason::SimultaneousElimination
    ));
}

#[test]
fn custom_named_and_inline_loadouts_control_starting_gear_and_withdrawal() {
    let mut s = scenario(p(4.5, 5.5), p(8.5, 5.5));
    s.loadouts.push(NamedLoadout {
        name: "TwoRounds".into(),
        entries: vec![
            LoadoutEntry {
                item_id: "rifle".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "rifle-ammo".into(),
                quantity: 2,
            },
        ],
    });
    s.units[0].loadout = Some(UnitLoadout::Named {
        name: "TwoRounds".into(),
    });
    s.units[0].doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
    s.units[0].doctrine.out_of_ammo_behavior = Some(OutOfAmmoBehavior::Withdraw);
    s.units[1].loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "water".into(),
            quantity: 1,
        }],
    });
    // Second unarmed enemy stays alive after the two 55-damage rounds kill unit 2, so unit 1 withdraws.
    let mut extra_enemy = s.units[1].clone();
    extra_enemy.id = 3;
    extra_enemy.position = p(16.5, 5.5);
    s.units.push(extra_enemy);
    let mut battle = Battle::new(s).unwrap();
    let start = battle.snapshot();
    let inventory = |i: usize| {
        start.units[i]
            .inventory
            .as_ref()
            .expect("all-seeing inventory")
    };
    assert_eq!(inventory(0).entries.len(), 2);
    assert_eq!(inventory(1).entries.len(), 1);
    assert!(inventory(1).left_hand.is_none());
    let withdrew = run_until(&mut battle, 160, |snap| {
        snap.units[0].shots_fired == 2 && snap.units[0].behavior == Behavior::FallingBack
    });
    assert!(
        withdrew,
        "unit with 2-round named loadout should fire twice then withdraw"
    );
}

#[test]
fn unlimited_time_limit_does_not_timeout() {
    let mut s = scenario(p(1.5, 1.5), p(30.5, 18.5));
    s.time_limit = None;
    let mut battle = Battle::new(s).unwrap();
    run(&mut battle, 200);
    assert!(battle.snapshot().result.is_none());
}

#[test]
fn fire_while_moving_doctrine_changes_shots_while_advancing() {
    let mut base = scenario(p(2.5, 5.5), p(12.5, 5.5));
    base.units[0].doctrine.engagement_distance = Some(2.0);
    base.units[0].doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
    base.units[1].doctrine.engagement_distance = Some(12.0);
    base.units[1].doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;

    let mut off = base.clone();
    off.units[0].doctrine.fire_while_moving = Some(false);
    let mut on = base;
    on.units[0].doctrine.fire_while_moving = Some(true);

    let mut battle_off = Battle::new(off).unwrap();
    let mut battle_on = Battle::new(on).unwrap();
    let mut off_shots_advancing = 0;
    let mut on_shots_advancing = 0;
    let mut prev_off = 0;
    let mut prev_on = 0;
    for _ in 0..80 {
        battle_off.step();
        battle_on.step();
        let snap_off = battle_off.snapshot();
        let snap_on = battle_on.snapshot();
        if snap_off.units[0].behavior == Behavior::Advancing {
            off_shots_advancing += snap_off.units[0].shots_fired - prev_off;
        }
        if snap_on.units[0].behavior == Behavior::Advancing {
            on_shots_advancing += snap_on.units[0].shots_fired - prev_on;
        }
        prev_off = snap_off.units[0].shots_fired;
        prev_on = snap_on.units[0].shots_fired;
    }
    assert_eq!(off_shots_advancing, 0);
    assert!(
        on_shots_advancing > 0,
        "expected moving soldier with fire_while_moving=true to fire while advancing"
    );
}

#[test]
fn stop_concludes_battle_as_stopped_draw_and_preserves_existing_result() {
    let mut s = scenario(p(1.5, 1.5), p(30.5, 18.5));
    s.time_limit = None;
    let mut battle = Battle::new(s).unwrap();
    run(&mut battle, 20);
    assert!(!battle.is_finished());
    let stopped = battle.stop();
    assert_eq!(stopped.winner, None);
    assert_eq!(stopped.reason, ResultReason::Stopped);
    assert!((stopped.elapsed - 1.0).abs() < 1e-9);
    assert_eq!(stopped.factions.len(), 2);
    assert!(stopped
        .factions
        .iter()
        .all(|f| f.survivors == 1 && f.casualties == 0));
    assert!(battle.is_finished());
    let frozen = battle.snapshot();
    run(&mut battle, 20);
    assert_eq!(battle.snapshot(), frozen);

    // Calling stop() after a natural elimination must keep the elimination result.
    let mut combat = Battle::new(scenario(p(3.5, 3.5), p(7.5, 3.5))).unwrap();
    assert!(run_until(&mut combat, 1000, |snap| snap.result.is_some()));
    let natural = combat.snapshot().result.unwrap();
    assert_eq!(combat.stop(), natural);
}

#[test]
fn engaging_soldier_fires_at_exposed_enemy_when_nearest_enemy_is_behind_shot_blocking_cover() {
    let mut map = ArenaMap::flat(16, 14);
    // 1.45 m parapet preserves eye-to-eye sight (1.6 m) while blocking all rifle shot rays (<= 1.4 m).
    map.obstacles.push(Obstacle {
        x: 5,
        y: 4,
        width: 1,
        height: 1,
        height_metres: 1.45,
    });
    let mut d = catalog().default_doctrine;
    d.engagement_distance = 12.0;
    d.fallback_hp = 0.0;
    d.grenades.policy = GrenadePolicy::Never;
    d.medical.policy = MedicalPolicy::Never;

    let shooter = UnitPlacement {
        id: 1,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(2.5, 4.5),
        doctrine: d.clone().into(),
        group: None,
        loadout: None,
        ..Default::default()
    };
    let covered = UnitPlacement {
        id: 2,
        faction: 1,
        definition_id: "infantry".into(),
        position: p(7.5, 4.5),
        doctrine: d.clone().into(),
        group: None,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let exposed = UnitPlacement {
        id: 3,
        faction: 1,
        definition_id: "infantry".into(),
        position: p(2.5, 11.5),
        doctrine: d.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };

    let mut battle = Battle::new(Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![shooter, covered, exposed],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    })
    .unwrap();

    run(&mut battle, 90);
    let snap = battle.snapshot();
    assert_eq!(snap.units[0].behavior, Behavior::Engaging);
    assert_eq!(
        snap.units[0].shots_fired, 2,
        "engaging soldier should fire 2 rifle shots in 90 ticks (stagger + 3.5 s cycle) at the exposed enemy"
    );
    assert_eq!(
        snap.units[1].hp.unwrap(),
        100.0,
        "nearer enemy behind shot-blocking cover must remain undamaged"
    );
    assert!(
        snap.units[2].hp.unwrap() < 100.0,
        "farther exposed enemy must receive fire and take damage"
    );
}
