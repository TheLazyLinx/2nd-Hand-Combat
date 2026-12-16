//! Unit tests for `Battle` orchestration, visibility/memory expiration, supply drain,
//! weapon-range closing, and unit-spec geometry (extracted from `battle.rs`, E13).

use super::*;
use crate::definitions::{STEP, TUNING};

impl Battle {
    /// Mutates the battle map mid-battle and rebuilds the terrain cache from it, as `Battle::new`
    /// does. Production maps never change after `Battle::new`.
    fn mutate_map_for_test(&mut self, mutate: impl FnOnce(&mut ArenaMap)) {
        mutate(&mut self.scenario.map);
        self.terrain = TerrainCache::new(&self.scenario.map);
    }
}

fn placement(id: u32, faction: u32, position: Point) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "test-instant-infantry".into(),
        position,
        doctrine: Doctrine {
            engagement_distance: 8.0,
            fallback_hp: 0.0,
            position_preference: PositionPreference::Balanced,
            route_preference: RoutePreference::Fastest,
            grenades: GrenadeDoctrine::default(),
            medical: MedicalDoctrine::default(),
            out_of_ammo_behavior: OutOfAmmoBehavior::default(),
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
            charge_trigger: ChargeTrigger::Distance,
            entrench_on_hold: true,
        }
        .into(),
        group: None,
        loadout: None,
        ..Default::default()
    }
}

#[test]
fn last_seen_is_individual_and_expires_without_hidden_updates() {
    let mut map = ArenaMap::flat(32, 20);
    map.obstacles.push(Obstacle {
        x: 5,
        y: 5,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    // Isolate unit 3 behind a full wall so unit 1 only sees unit 2 initially.
    map.obstacles.push(Obstacle {
        x: 15,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 2.5,
    });
    let scenario = Scenario {
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                placement(1, 0, Point { x: 3.5, y: 5.5 }),
                placement(2, 1, Point { x: 4.5, y: 5.5 }),
                placement(3, 1, Point { x: 30.5, y: 18.5 }),
            ],
        )
    };
    let mut battle = Battle::new(scenario).unwrap();
    battle.step();
    battle.units[1].nav.position = Point { x: 6.5, y: 5.5 };
    battle.units[1].vitals.hp = 0.0;
    battle.step();
    assert_eq!(battle.snapshot().units[0].target_id, None);
    assert_eq!(
        battle.units[0].perception.primary().unwrap().position,
        Point { x: 4.5, y: 5.5 }
    );
    for _ in 0..201 {
        battle.step();
    }
    assert!(battle.units[0].perception.primary().is_none());
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
}

fn test_battle() -> Battle {
    let mut map = ArenaMap::flat(32, 20);
    map.patrol = vec![Point { x: 12.5, y: 10.5 }];
    // Wall isolates the two sides at start so tests explicitly control contact.
    map.obstacles.push(Obstacle {
        x: 16,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 2.5,
    });
    Battle::new(Scenario {
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                placement(1, 0, Point { x: 2.5, y: 10.5 }),
                placement(2, 1, Point { x: 28.5, y: 10.5 }),
            ],
        )
    })
    .unwrap()
}

#[test]
fn new_sighting_interrupts_patrol_on_the_next_tick() {
    let mut battle = test_battle();
    // Advance past first-decision stagger so patrol and immediate sighting interrupts run on single ticks.
    battle.tick = 20;
    battle.step();
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
    battle.units[1].nav.position = Point { x: 8.5, y: 10.5 };
    battle.step();
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::Engaging);
    assert_eq!(battle.snapshot().units[0].shots_fired, 1);
}

#[test]
fn threshold_crossing_interrupts_engagement() {
    let mut battle = test_battle();
    battle.tick = 20;
    battle.units[1].nav.position = Point { x: 8.5, y: 10.5 };
    battle.units[0].vitals.hp = 80.0;
    battle.units[0].doctrine.fallback_hp = 50.0;
    // He does not fire back this tick: his point-blank shot could put the enemy down (ADR 0031
    // §1) and end the battle before his fallback decision.
    battle.units[0].combat.action_cooldown = 200;
    battle.step();
    // One point-blank rifle hit (ADR 0023 §3): condition 80 drops by a loss inside the hit zone's
    // band, below `fallback_hp = 50`, and leaves the soldier upright and walking wounded.
    let snap = battle.snapshot();
    let wound = snap.units[0]
        .vitals
        .as_ref()
        .expect("infantry carries the wound model");
    let zone = wound.last_hit_zone.expect("the point-blank shot must hit");
    assert_eq!(wound.injury, InjuryState::LightlyWounded);
    let rifle = crate::catalog().weapons[0].damage;
    let (lo, hi) =
        crate::wounds::condition_loss_range(zone, rifle, &crate::wounds::STANDARD_WOUNDS);
    let loss = 80.0 - snap.units[0].hp.unwrap();
    assert!(
        (lo - 1e-9..=hi + 1e-9).contains(&loss),
        "{zone:?} hit must cost {lo}..{hi} condition, cost {loss}"
    );
    assert!(
        snap.units[0].hp.unwrap() < 50.0,
        "the hit must cross fallback_hp"
    );
    battle.step();
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::FallingBack);
}

#[test]
fn fallback_reconsiders_when_threat_moves_across_unit() {
    let mut battle = test_battle();
    battle.tick = 20;
    battle.units[0].nav.position = Point { x: 10.5, y: 10.5 };
    battle.units[1].nav.position = Point { x: 14.5, y: 10.5 };
    battle.units[0].doctrine.fallback_hp = 100.0;
    battle.step();
    assert!(battle.units[0].nav.goal.unwrap().x < 10.5);
    battle.units[1].nav.position = Point { x: 5.5, y: 10.5 };
    for _ in 0..10 {
        battle.step();
    }
    assert!(battle.units[0].nav.goal.unwrap().x > battle.units[0].nav.position.x);
}

#[test]
fn simultaneous_damage_takes_priority_over_final_tick_timeout() {
    let mut battle = test_battle();
    battle.scenario.time_limit = Some(2.0);
    battle.tick = 39;
    battle.units[0].nav.position = Point { x: 3.5, y: 10.5 };
    battle.units[1].nav.position = Point { x: 7.5, y: 10.5 };
    battle.units[0].vitals.hp = 15.0;
    battle.units[1].vitals.hp = 15.0;
    battle.step();
    let result = battle.snapshot().result.unwrap();
    assert_eq!(result.reason, ResultReason::SimultaneousElimination);
    assert_eq!(result.winner, None);
    assert_eq!(result.factions.iter().map(|f| f.casualties).sum::<u32>(), 2);
}

#[test]
fn all_seen_threats_retain_individual_last_positions_until_expiry() {
    let map = ArenaMap::flat(32, 20);
    let mut battle = Battle::new(Scenario {
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                placement(1, 0, Point { x: 2.5, y: 5.5 }),
                placement(2, 1, Point { x: 6.5, y: 5.5 }),
                placement(3, 1, Point { x: 7.5, y: 7.5 }),
            ],
        )
    })
    .unwrap();
    // Keep units stationary so only observation changes drive this regression.
    for u in &mut battle.units {
        u.doctrine.fallback_hp = 100.0;
    }
    battle.step();
    assert_eq!(battle.units[0].perception.threats().len(), 2);
    let last_seen = battle.units[0]
        .perception
        .threats()
        .iter()
        .find(|m| m.id == 2)
        .unwrap()
        .position;
    battle.mutate_map_for_test(|map| {
        map.obstacles.push(Obstacle {
            x: 8,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 2.4,
        })
    });
    battle.units[1].nav.position = Point { x: 9.5, y: 5.5 };
    battle.units[0].nav.position = Point { x: 2.5, y: 5.5 };
    battle.units[2].nav.position = Point { x: 7.5, y: 7.5 };
    battle.step();
    assert_eq!(battle.units[0].perception.target, Some(3));
    assert_eq!(battle.units[0].perception.threats().len(), 2);
    assert_eq!(
        battle.units[0]
            .perception
            .threats()
            .iter()
            .find(|m| m.id == 2)
            .unwrap()
            .position,
        last_seen
    );
    // Advancing time while the enemy remains hidden must expire that contact.
    battle.tick = 202;
    battle.units[0].nav.position = Point { x: 2.5, y: 5.5 };
    battle.step();
    assert!(battle.units[0]
        .perception
        .threats()
        .iter()
        .all(|m| m.id != 2));
}

/// Sets every soldier's food and water, as if the battle opened after a long march.
fn set_needs(battle: &mut Battle, nutrition: f64, hydration: f64) {
    for u in &mut battle.units {
        u.sustainment.nutrition = nutrition;
        u.sustainment.hydration = hydration;
    }
}

/// Steps `battle` `ticks` times and returns each soldier's expected condition loss from the
/// shortage drain (ADR 0023 §2): each tick, after this tick's sustainment drain, a shortage below
/// the threshold costs `rate × deficit / threshold` condition per second.
fn step_with_expected_shortage_loss(battle: &mut Battle, ticks: u32) -> Vec<f64> {
    let threshold = TUNING.shortage_threshold;
    let mut expected_loss = vec![0.0; battle.units.len()];
    for _ in 0..ticks {
        if battle.result.is_none() {
            for (loss, u) in expected_loss.iter_mut().zip(&battle.units) {
                let s = &u.sustainment;
                let nutrition = (s.nutrition - TUNING.nutrition_drain_per_second * STEP).max(0.0);
                let hydration = (s.hydration - TUNING.hydration_drain_per_second * STEP).max(0.0);
                let mut drain = 0.0;
                if nutrition < threshold {
                    drain += crate::wounds::NUTRITION_CONDITION_DRAIN_PER_S
                        * ((threshold - nutrition) / threshold);
                }
                if hydration < threshold {
                    drain += crate::wounds::HYDRATION_CONDITION_DRAIN_PER_S
                        * ((threshold - hydration) / threshold);
                }
                *loss += drain * STEP;
            }
        }
        battle.step();
    }
    expected_loss
}

#[test]
fn long_battle_consumes_supplies_repeatably_then_terminal_state_freezes() {
    let mut battle = test_battle();
    assert!(battle
        .snapshot()
        .units
        .iter()
        .all(|unit| unit.terrain.movement_multiplier == 0.0));
    battle.scenario.map.patrol.clear();
    battle.scenario.time_limit = Some(200.0);
    let mut replay = Battle::new(battle.scenario.clone()).unwrap();
    // Low on food and water at the start: each soldier eats and drinks both his rations and
    // waters (10 -> 50 -> 90), then the real-time drain runs for the rest of the battle.
    set_needs(&mut battle, 10.0, 10.0);
    set_needs(&mut replay, 10.0, 10.0);
    let expected_loss = step_with_expected_shortage_loss(&mut battle, 4000);
    for _ in 0..4000 {
        replay.step();
    }
    let terminal = battle.snapshot();
    assert_eq!(terminal, replay.snapshot());
    assert_eq!(
        terminal.result.as_ref().unwrap().reason,
        ResultReason::Timeout
    );
    let elapsed = battle.elapsed();
    for (unit, loss) in terminal.units.iter().zip(&expected_loss) {
        // Starting below the shortage threshold costs condition only until the first meal and drink.
        assert!(*loss > 0.0, "the opening shortage must cost some condition");
        assert!(
            (unit.hp.unwrap() - (100.0 - loss)).abs() < 1e-9,
            "condition must fall by exactly the shortage drain {loss}, got {}",
            unit.hp.unwrap()
        );
        assert_eq!(unit.shots_fired, 0);
        let inventory = unit.inventory.as_ref().expect("all-seeing inventory");
        let sustainment = unit.sustainment.as_ref().expect("all-seeing sustainment");
        // Starts at 9,244 g / 6,080 mL (after filling 8-round tube), then consumes 2 rations + 2 waters.
        assert_eq!(inventory.weight_grams, 7244);
        assert_eq!(inventory.stowed_volume_ml, 3480);
        let expect_n = 90.0 - TUNING.nutrition_drain_per_second * elapsed;
        let expect_h = 90.0 - TUNING.hydration_drain_per_second * elapsed;
        assert!((sustainment.nutrition - expect_n).abs() < 1e-7);
        assert!((sustainment.hydration - expect_h).abs() < 1e-7);
        assert!(!sustainment.nutrition_shortage && !sustainment.hydration_shortage);
        for id in ["ration", "water"] {
            assert_eq!(
                inventory
                    .uses
                    .iter()
                    .find(|used| used.item_id == id)
                    .unwrap()
                    .count,
                2
            );
        }
    }
    for _ in 0..20 {
        battle.step();
    }
    assert_eq!(battle.snapshot(), terminal);
}

#[test]
fn shortage_without_supplies_drains_condition_by_the_deficit_rate() {
    let mut battle = test_battle();
    battle.scenario.map.patrol.clear();
    battle.scenario.time_limit = Some(200.0);
    let mut battle = Battle::new(battle.scenario.clone()).unwrap();
    // Out of food and water, with nothing left to eat or drink.
    for u in &mut battle.units {
        for item in [crate::inventory::ITEM_RATION, crate::inventory::ITEM_WATER] {
            while u.inventory.use_item_by_id(item).is_ok() {}
        }
    }
    set_needs(&mut battle, 5.0, 5.0);
    let expected_loss = step_with_expected_shortage_loss(&mut battle, 4000);
    let terminal = battle.snapshot();
    for (unit, loss) in terminal.units.iter().zip(&expected_loss) {
        assert!(*loss > 1.0, "the shortage must cost condition");
        assert!(
            (unit.hp.unwrap() - (100.0 - loss)).abs() < 1e-9,
            "condition must fall by exactly the shortage drain {loss}, got {}",
            unit.hp.unwrap()
        );
        let sustainment = unit.sustainment.as_ref().expect("all-seeing sustainment");
        assert!(sustainment.nutrition_shortage && sustainment.hydration_shortage);
    }
}

#[test]
fn unreachable_memory_returns_unit_to_patrol_in_battle() {
    let mut battle = test_battle();
    battle.tick = 20;
    battle.units[0]
        .perception
        .remember_for_test(Point { x: 20.5, y: 10.5 }, 0);
    battle.step();
    assert!(battle.units[0].perception.primary().unwrap().investigated);
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::Searching);
    assert!(battle.snapshot().units[0].position.x > 2.5);
}

#[test]
fn short_range_weapon_closes_to_weapon_range_and_fires() {
    let map = ArenaMap::flat(20, 8);
    let mut shooter = placement(1, 0, Point { x: 2.5, y: 4.5 });
    shooter.doctrine.engagement_distance = Some(10.0);
    shooter.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
    shooter.doctrine.medical.as_mut().unwrap().policy = MedicalPolicy::Never;
    shooter.loadout = Some(UnitLoadout::Inline {
        entries: vec![
            LoadoutEntry {
                item_id: "test-carbine".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "rifle-ammo".into(),
                quantity: 30,
            },
        ],
    });
    let mut target = placement(2, 1, Point { x: 11.5, y: 4.5 });
    target.doctrine.engagement_distance = Some(12.0);
    target.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
    target.doctrine.medical.as_mut().unwrap().policy = MedicalPolicy::Never;
    // Unarmed target holds position so we isolate shooter approach distance.
    target.loadout = Some(UnitLoadout::Inline { entries: vec![] });

    let mut battle = Battle::new(Scenario {
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(map, vec![shooter, target])
    })
    .unwrap();

    // Step past first-decision stagger (up to 20 ticks).
    for _ in 0..20 {
        battle.step();
        if battle.snapshot().units[0].behavior == Behavior::Advancing {
            break;
        }
    }
    // Distance is 9.0 m (< doctrine 10.0 m, > test-carbine 5.0 m): must advance, not hold!
    assert_eq!(battle.snapshot().units[0].behavior, Behavior::Advancing);
    assert_eq!(battle.snapshot().units[0].shots_fired, 0);

    let mut fired_distance = None;
    for _ in 0..200 {
        battle.step();
        let snap = battle.snapshot();
        if snap.units[0].shots_fired > 0 {
            fired_distance = Some(snap.units[0].position.distance(snap.units[1].position));
            break;
        }
    }
    let dist = fired_distance.expect("short-range unit should close and fire");
    assert!(
        dist <= 5.0 + 1e-6,
        "short-range weapon must close within 5.0 m range before firing, got {dist}"
    );
}

#[test]
fn unit_definition_speed_controls_movement_and_routing_arrival() {
    let mut map = ArenaMap::flat(36, 8);
    map.obstacles.push(Obstacle {
        x: 8,
        y: 2,
        width: 1,
        height: 4,
        height_metres: 2.4,
    });
    // Isolate the opposing unit so patrol movement is never interrupted by combat.
    map.obstacles.push(Obstacle {
        x: 32,
        y: 0,
        width: 1,
        height: 8,
        height_metres: 2.4,
    });
    map.patrol = vec![Point { x: 14.5, y: 4.5 }];
    let equal_loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "water".into(),
            quantity: 1,
        }],
    });

    let run_arrival_ticks = |definition_id: &str| -> u32 {
        let mut mover = placement(1, 0, Point { x: 2.5, y: 4.5 });
        mover.definition_id = definition_id.into();
        mover.loadout = equal_loadout.clone();
        // Place the opposing unit behind the wall at x=32 so movement is isolated.
        let mut distant_foe = placement(2, 1, Point { x: 34.5, y: 4.5 });
        distant_foe.loadout = equal_loadout.clone();
        let mut battle = Battle::new(Scenario {
            time_limit: Some(180.0),
            ..crate::test_builders::scenario(map.clone(), vec![mover, distant_foe])
        })
        .unwrap();
        battle.units[0].nav.patrol_index = 0;
        for tick in 1..=600 {
            battle.step();
            if battle.units[0]
                .nav
                .position
                .distance(Point { x: 14.5, y: 4.5 })
                < 0.5
            {
                return tick;
            }
        }
        panic!("{definition_id} failed to reach patrol waypoint in 600 ticks");
    };

    let infantry_ticks = run_arrival_ticks("infantry");
    let scout_ticks = run_arrival_ticks("test-scout");
    assert!(
        scout_ticks * 2 <= infantry_ticks + 4,
        "4 m/s test-scout ({scout_ticks} ticks) should arrive at least twice as fast as 1.4 m/s infantry ({infantry_ticks} ticks)"
    );
}

#[test]
fn unit_definition_eye_height_and_spotting_range_control_sight_and_fire() {
    // 1.8 m wall blocks infantry (eye 1.6 m, muzzle 1.4 m) but not test-scout (eye 2.2 m, muzzle 2.0 m).
    let mut wall_map = ArenaMap::flat(14, 6);
    wall_map.obstacles.push(Obstacle {
        x: 6,
        y: 2,
        width: 1,
        height: 2,
        height_metres: 1.8,
    });
    let make_pair = |def_id: &str| {
        let mut a = placement(1, 0, Point { x: 4.5, y: 3.0 });
        let mut b = placement(2, 1, Point { x: 8.5, y: 3.0 });
        a.definition_id = def_id.into();
        b.definition_id = def_id.into();
        a.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
        b.doctrine.grenades.as_mut().unwrap().policy = GrenadePolicy::Never;
        Battle::new(Scenario {
            time_limit: Some(60.0),
            ..crate::test_builders::scenario(wall_map.clone(), vec![a, b])
        })
        .unwrap()
    };
    let mut inf_battle = make_pair("infantry");
    inf_battle.step();
    assert_eq!(inf_battle.snapshot().units[0].target_id, None);
    assert_eq!(inf_battle.snapshot().units[0].shots_fired, 0);

    let mut scout_battle = make_pair("test-scout");
    scout_battle.step();
    assert_eq!(scout_battle.snapshot().units[0].target_id, Some(2));
    assert_eq!(scout_battle.snapshot().units[0].shots_fired, 1);

    // Open ground at 25.0 m: beyond test-scout spotting_range (18.0 m), inside infantry spotting_range (300.0 m).
    let open_map = ArenaMap::flat(32, 6);
    let mut scout = placement(1, 0, Point { x: 2.5, y: 3.0 });
    scout.definition_id = "test-scout".into();
    let inf = placement(2, 1, Point { x: 27.5, y: 3.0 });
    let mut range_battle = Battle::new(Scenario {
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(open_map, vec![scout, inf])
    })
    .unwrap();
    range_battle.step();
    let snap = range_battle.snapshot();
    assert_eq!(snap.units[0].target_id, None);
    assert_eq!(snap.units[1].target_id, Some(1));
}
