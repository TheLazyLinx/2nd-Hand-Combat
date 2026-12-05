//! Native acceptance tests for Officer Mode v1 (ADR 0021 Part B):
//! - Zero-delay commander self-movement & CommanderFollow tracking
//! - Voice / whistle / messenger delivery delay and gunfire attenuation
//! - Morale-gate compliance across Steady / Shaken / Pinned / Broken
//! - Commander POV delayed squad reports and zero-leak privacy invariant
//! - Automatic 2IC handover with disruption lag (never ends battle on officer casualty)
//! - Deterministic `(scenario, seed, order_log)` bit-identical replay and invalid-order rejection

use super::*;
use crate::{
    battle::Battle,
    definitions::{catalog, STEP},
    validation::validate_scenario,
};

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn flat_factions() -> Vec<FactionDefinition> {
    vec![
        FactionDefinition {
            id: 0,
            name: "Blue".into(),
            color: 0x315f62,
            patrol_direction: PatrolDirection::Forward,
            doctrine: DoctrineOverrides::default(),
        },
        FactionDefinition {
            id: 1,
            name: "Red".into(),
            color: 0xa24f32,
            patrol_direction: PatrolDirection::Reverse,
            doctrine: DoctrineOverrides::default(),
        },
    ]
}

fn soldier(id: u32, faction: u32, def_id: &str, pos: Point, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: def_id.into(),
        position: pos,
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        group,
        loadout: None,
        ..Default::default()
    }
}

fn unit_by_id(snap: &Snapshot, id: u32) -> &UnitSnapshot {
    snap.units
        .iter()
        .find(|u| u.id == id)
        .expect("unit present in snapshot")
}

fn base_officer_scenario(
    width: u32,
    height: u32,
    groups: Vec<GroupDefinition>,
    units: Vec<UnitPlacement>,
    commander_unit_id: Option<u32>,
) -> Scenario {
    Scenario {
        map: ArenaMap::flat(width, height),
        seed: 77,
        factions: flat_factions(),
        groups,
        units,
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id,
            allow_all_seeing_viewer: false,
        }),
        time_limit: Some(300.0),
    }
}

#[test]
fn commander_move_applies_with_zero_delay_and_commander_follow_tracks_squad() {
    let groups = vec![GroupDefinition {
        id: 10,
        name: "1st Squad".into(),
        faction: 0,
        parent: None,
        leader: Some(2),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    let units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
        soldier(2, 0, "fr-infantry-1914", p(22.5, 20.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(22.5, 22.5), Some(10)),
        soldier(20, 1, "de-infantry-1914", p(110.5, 20.5), None),
    ];
    let mut scenario = base_officer_scenario(120, 40, groups, units, Some(1));
    // Shield dummy enemy 20 behind a wall so riflemen don't snipe it and end the battle mid-test.
    scenario.map.obstacles.push(Obstacle {
        x: 105,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let mut battle = Battle::new(scenario).expect("valid scenario");
    assert_eq!(battle.active_commander_id(), Some(1));

    // Zero-delay self-move: queued at tick 0, begins moving on tick 1 immediately (no in-transit delay).
    let seq = battle
        .queue_order(OrderInput {
            target: OrderTarget::CommanderSelf,
            payload: OrderPayload::CommanderMove {
                destination: p(18.5, 20.5),
                route: Some(RoutePreference::Fastest),
            },
            plan: None,
        })
        .expect("commander move accepted");
    assert_eq!(seq, 1);

    battle.step();
    let snap1 = battle.snapshot();
    assert!(
        snap1
            .officer
            .as_ref()
            .expect("officer snapshot")
            .in_transit_orders
            .is_empty(),
        "CommanderSelf move must apply immediately without in-transit delay"
    );
    let cmd1 = unit_by_id(&snap1, 1);
    assert!(
        cmd1.position.x > 10.5,
        "commander should begin advancing on tick 1 immediately, got x={}",
        cmd1.position.x
    );

    // Step until commander reaches (18.5, 20.5) (~8 m at ~1.25 m/s ≈ 6.4 s -> 150 ticks),
    // then switch to CommanderFollow behind squad 10.
    for _ in 0..160 {
        battle.step();
    }
    let arrived = unit_by_id(&battle.snapshot(), 1).position;
    assert!(
        arrived.distance(p(18.5, 20.5)) < 1.0,
        "commander should reach ordered move destination, got {:?}",
        arrived
    );

    // Order squad 10 forward to (60.5, 20.5) and tell commander to follow 8 m behind squad 10.
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::MoveAdvance {
                destination: p(60.5, 20.5),
                route: Some(RoutePreference::Fastest),
            },
            plan: None,
        })
        .expect("group move accepted");
    battle
        .queue_order(OrderInput {
            target: OrderTarget::CommanderSelf,
            payload: OrderPayload::CommanderFollow {
                group_id: 10,
                distance_m: 8.0,
            },
            plan: None,
        })
        .expect("commander follow accepted");

    for _ in 0..500 {
        battle.step();
    }
    let snap_end = battle.snapshot();
    let cmd_end = unit_by_id(&snap_end, 1).position;
    let squad_leader_end = unit_by_id(&snap_end, 2).position;
    assert!(
        squad_leader_end.x > 45.0,
        "squad leader should advance toward objective, got x={}",
        squad_leader_end.x
    );
    assert!(
        cmd_end.x > 35.0 && cmd_end.x < squad_leader_end.x,
        "commander following squad should trail behind advancing squad: cmd={cmd_end:?}, leader={squad_leader_end:?}"
    );
}

#[test]
fn delivery_delay_scales_voice_whistle_messenger_and_attenuates_under_gunfire() {
    let groups = vec![
        GroupDefinition {
            id: 10,
            name: "Near Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
        GroupDefinition {
            id: 11,
            name: "Whistle Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(3),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
        GroupDefinition {
            id: 12,
            name: "Far Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(4),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
    ];
    // fr-officer-1914 voice_range = 30 m -> whistle range = 30 * 1.35 = 40.5 m.
    // Squad 10 at 20 m (Voice), Squad 11 at 36 m (Whistle for Hold, Messenger for FallBackRally),
    // Squad 12 at 120 m (Messenger).
    let units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
        soldier(2, 0, "fr-infantry-1914", p(30.5, 20.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(46.5, 20.5), Some(11)),
        soldier(4, 0, "fr-infantry-1914", p(130.5, 20.5), Some(12)),
        soldier(99, 1, "de-infantry-1914", p(180.5, 20.5), None),
    ];
    let mut scenario = base_officer_scenario(200, 40, groups, units, Some(1));
    scenario.map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let mut battle = Battle::new(scenario).expect("valid scenario");

    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .unwrap();
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 11 },
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .unwrap();
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 11 },
            payload: OrderPayload::FallBackRally {
                destination: p(15.5, 20.5),
            },
            plan: None,
        })
        .unwrap();
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 12 },
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .unwrap();

    battle.step();
    let officer = battle.officer_snapshot().expect("officer snapshot");
    assert_eq!(officer.in_transit_orders.len(), 4);

    let o_voice = officer
        .in_transit_orders
        .iter()
        .find(|o| o.seq == 1)
        .unwrap();
    let o_whistle = officer
        .in_transit_orders
        .iter()
        .find(|o| o.seq == 2)
        .unwrap();
    let o_complex_mid = officer
        .in_transit_orders
        .iter()
        .find(|o| o.seq == 3)
        .unwrap();
    let o_far = officer
        .in_transit_orders
        .iter()
        .find(|o| o.seq == 4)
        .unwrap();

    assert_eq!(o_voice.transport, OrderTransport::Voice);
    assert_eq!(o_whistle.transport, OrderTransport::Whistle);
    assert_eq!(
        o_complex_mid.transport,
        OrderTransport::Messenger,
        "FallBackRally is not whistle-capable, so 52 m falls back to Messenger"
    );
    assert_eq!(o_far.transport, OrderTransport::Messenger);
    assert!(
        o_voice.deliver_tick < o_whistle.deliver_tick
            && o_whistle.deliver_tick < o_complex_mid.deliver_tick
            && o_complex_mid.deliver_tick < o_far.deliver_tick,
        "delivery ticks must strictly scale Voice < Whistle < Mid Messenger < Far Messenger: {}, {}, {}, {}",
        o_voice.deliver_tick,
        o_whistle.deliver_tick,
        o_complex_mid.deliver_tick,
        o_far.deliver_tick
    );

    // Under heavy gunfire noise (ADR 0021 Part A), Squad 10 at 20 m falls outside attenuated voice
    // range (30 * (1 - 0.65 * 0.70) = 16.35 m) and downgrades from Voice to Messenger for FallBackRally.
    battle.units_mut_for_test()[0].local_noise = 70.0;
    battle.units_mut_for_test()[1].local_noise = 70.0;
    let seq_noisy = battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::FallBackRally {
                destination: p(5.5, 20.5),
            },
            plan: None,
        })
        .unwrap();
    battle.step();
    let officer_noisy = battle.officer_snapshot().expect("officer snapshot");
    let noisy_order = officer_noisy
        .in_transit_orders
        .iter()
        .find(|o| o.seq == seq_noisy)
        .expect("noisy order in transit");
    assert_eq!(
        noisy_order.transport,
        OrderTransport::Messenger,
        "heavy gunfire noise must shrink voice range below 20 m so non-whistle order uses Messenger"
    );
    assert!(
        officer_noisy.effective_voice_range < 20.0,
        "HUD effective_voice_range should reflect gunfire attenuation, got {}",
        officer_noisy.effective_voice_range
    );
}

#[test]
fn delivered_orders_pass_through_morale_gate_steady_shaken_pinned_broken() {
    let groups = vec![GroupDefinition {
        id: 10,
        name: "Assault Squad".into(),
        faction: 0,
        parent: None,
        leader: Some(2),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    // Place commander and 4 soldiers in group 10 within voice range (5 m); enemy far away so
    // morale stays at injected states for clean verification.
    let units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
        soldier(2, 0, "fr-infantry-1914", p(14.5, 16.5), Some(10)), // Steady
        soldier(3, 0, "fr-infantry-1914", p(14.5, 19.5), Some(10)), // Shaken
        soldier(4, 0, "fr-infantry-1914", p(14.5, 22.5), Some(10)), // Pinned
        soldier(5, 0, "fr-infantry-1914", p(14.5, 25.5), Some(10)), // Broken
        soldier(99, 1, "de-infantry-1914", p(180.5, 20.5), None),
    ];
    let mut scenario = base_officer_scenario(200, 40, groups, units, Some(1));
    scenario.map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let mut battle = Battle::new(scenario).expect("valid scenario");

    // Queue AssaultCharge at tick 0 -> delivers via Voice at tick 21 (1.0 s).
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::AssaultCharge {
                target_point: p(60.5, 20.5),
            },
            plan: None,
        })
        .unwrap();

    // Advance until right before delivery, inject distinct morale states, then deliver & step.
    for _ in 0..20 {
        battle.step();
    }
    let set_morale = |u: &mut crate::unit::Unit,
                      morale: f64,
                      band: crate::morale::Band,
                      pinned: bool,
                      suppression: f64| {
        if let Some(m) = u.morale.as_mut() {
            m.morale = morale;
            m.band = band;
            m.pinned = pinned;
            m.suppression = suppression;
        }
    };
    set_morale(
        &mut battle.units_mut_for_test()[1],
        90.0,
        crate::morale::Band::Steady,
        false,
        0.0,
    ); // id 2 Steady
    set_morale(
        &mut battle.units_mut_for_test()[2],
        40.0,
        crate::morale::Band::Shaken,
        false,
        0.0,
    ); // id 3 Shaken
    set_morale(
        &mut battle.units_mut_for_test()[3],
        80.0,
        crate::morale::Band::Steady,
        true,
        85.0,
    ); // id 4 Pinned
    set_morale(
        &mut battle.units_mut_for_test()[4],
        5.0,
        crate::morale::Band::Broken,
        false,
        0.0,
    ); // id 5 Broken

    for _ in 0..4 {
        // Refresh morale bands so natural decay doesn't move them across boundaries during check.
        set_morale(
            &mut battle.units_mut_for_test()[2],
            40.0,
            crate::morale::Band::Shaken,
            false,
            0.0,
        );
        set_morale(
            &mut battle.units_mut_for_test()[3],
            80.0,
            crate::morale::Band::Steady,
            true,
            85.0,
        );
        set_morale(
            &mut battle.units_mut_for_test()[4],
            5.0,
            crate::morale::Band::Broken,
            false,
            0.0,
        );
        battle.step();
    }
    let snap = battle.snapshot();
    assert_eq!(
        unit_by_id(&snap, 2).behavior,
        Behavior::Charging,
        "Steady soldier must execute AssaultCharge (snap={:?}, officer={:?})",
        unit_by_id(&snap, 2),
        snap.officer
    );
    assert_ne!(
        unit_by_id(&snap, 3).behavior,
        Behavior::Charging,
        "Shaken soldier must refuse AssaultCharge"
    );
    // A Pinned soldier settles one obey/disobey roll for the charge (ADR 0024 §4): refusing, he
    // stays Pinned in place via morale::gate; obeying, the pin is lifted and he charges.
    let pinned_obeys = battle
        .pinned_verdict_for_test(3)
        .expect("a pinned soldier ordered to charge must settle a verdict");
    let expected = if pinned_obeys {
        Behavior::Charging
    } else {
        Behavior::Pinned
    };
    assert_eq!(
        unit_by_id(&snap, 4).behavior,
        expected,
        "Pinned soldier (obeys={pinned_obeys}) must follow his settled verdict on AssaultCharge"
    );
    assert_eq!(
        unit_by_id(&snap, 5).behavior,
        Behavior::Routing,
        "Broken soldier must ignore AssaultCharge and keep Routing"
    );

    // Now test MoveAdvance: Pinned refuses MoveAdvance, while Shaken hesitates for 2 s then obeys.
    // Also test FallBackRally: Pinned DOES obey FallBackRally via morale::gate!
    let mut s2 = base_officer_scenario(
        200,
        40,
        vec![GroupDefinition {
            id: 10,
            name: "Line Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
            soldier(2, 0, "fr-infantry-1914", p(14.5, 18.5), Some(10)), // Shaken
            soldier(3, 0, "fr-infantry-1914", p(14.5, 22.5), Some(10)), // Pinned
            soldier(99, 1, "de-infantry-1914", p(180.5, 20.5), None),
        ],
        Some(1),
    );
    s2.map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let mut b2 = Battle::new(s2).unwrap();
    b2.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::MoveAdvance {
            destination: p(55.5, 20.5),
            route: Some(RoutePreference::Fastest),
        },
        plan: None,
    })
    .unwrap();
    for _ in 0..23 {
        set_morale(
            &mut b2.units_mut_for_test()[1],
            40.0,
            crate::morale::Band::Shaken,
            false,
            0.0,
        );
        set_morale(
            &mut b2.units_mut_for_test()[2],
            80.0,
            crate::morale::Band::Steady,
            true,
            85.0,
        );
        b2.step();
    }
    let snap_hesitate = b2.snapshot();
    assert_ne!(
        unit_by_id(&snap_hesitate, 2).behavior,
        Behavior::Advancing,
        "Shaken soldier should hesitate for 2 s right after MoveAdvance delivery"
    );
    let pinned_obeys = b2
        .pinned_verdict_for_test(2)
        .expect("a pinned soldier ordered to advance must settle a verdict");
    let pinned_expected = if pinned_obeys {
        Behavior::Advancing
    } else {
        Behavior::Pinned
    };
    assert_eq!(
        unit_by_id(&snap_hesitate, 3).behavior,
        pinned_expected,
        "Pinned soldier (obeys={pinned_obeys}) must follow his settled verdict on MoveAdvance"
    );
    for _ in 0..45 {
        set_morale(
            &mut b2.units_mut_for_test()[1],
            40.0,
            crate::morale::Band::Shaken,
            false,
            0.0,
        );
        set_morale(
            &mut b2.units_mut_for_test()[2],
            80.0,
            crate::morale::Band::Steady,
            true,
            85.0,
        );
        b2.step();
    }
    let snap_after = b2.snapshot();
    assert_eq!(
        unit_by_id(&snap_after, 2).behavior,
        Behavior::Advancing,
        "Shaken soldier must execute MoveAdvance after 2 s hesitation"
    );
    assert_eq!(
        b2.pinned_verdict_for_test(2),
        Some(pinned_obeys),
        "one roll per order: the verdict must not change while the order stands"
    );
    assert_eq!(
        unit_by_id(&snap_after, 3).behavior,
        pinned_expected,
        "Pinned soldier keeps his verdict for the whole MoveAdvance order"
    );

    // FallBackRally must pass morale::gate for the Pinned soldier (crawl back).
    b2.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::FallBackRally {
            destination: p(4.5, 22.5),
        },
        plan: None,
    })
    .unwrap();
    for _ in 0..25 {
        set_morale(
            &mut b2.units_mut_for_test()[2],
            80.0,
            crate::morale::Band::Steady,
            true,
            85.0,
        );
        b2.step();
    }
    assert_eq!(
        unit_by_id(&b2.snapshot(), 3).behavior,
        Behavior::FallingBack,
        "Pinned soldier must be allowed to obey FallBackRally through morale::gate"
    );
}

#[test]
fn commander_pov_delays_squad_reports_and_never_leaks_distant_sightings_or_unseen_enemies() {
    let groups = vec![GroupDefinition {
        id: 10,
        name: "Forward Scout Squad".into(),
        faction: 0,
        parent: None,
        leader: Some(2),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    // Map 220x40 with a tall wall at x=40 separating the rear commander (x=10) from the forward
    // squad (x=110) and enemy (x=145). Commander cannot see the enemy directly (wall + 135 m).
    // Forward squad at x=110 sees enemy at x=145 immediately (35 m clear LOS).
    let mut map = ArenaMap::flat(220, 40);
    map.obstacles.push(Obstacle {
        x: 40,
        y: 0,
        width: 2,
        height: 40,
        height_metres: 5.0,
    });
    // Give scout and enemy unarmed loadouts with ContinueDoctrine so they observe each other
    // cleanly for 45 s without shooting and ending the battle before the 100 m runner arrives.
    let mut forward = soldier(2, 0, "fr-infantry-1914", p(110.5, 20.5), Some(10));
    forward.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    forward.doctrine.out_of_ammo_behavior = Some(OutOfAmmoBehavior::ContinueDoctrine);
    let mut enemy = soldier(50, 1, "de-infantry-1914", p(145.5, 20.5), None);
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    enemy.doctrine.out_of_ammo_behavior = Some(OutOfAmmoBehavior::ContinueDoctrine);
    let scenario = Scenario {
        map,
        seed: 19,
        factions: flat_factions(),
        groups,
        units: vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
            forward,
            enemy,
        ],
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        }),
        time_limit: Some(300.0),
    };
    let mut battle = Battle::new(scenario).expect("valid scenario");
    let cmd_viewer = Viewer::Commander { unit_id: 1 };
    let faction_viewer = Viewer::Faction { faction_id: 0 };

    // Step 2 ticks: forward squad (id 2) sees enemy 50, so Faction POV sees enemy 50 live,
    // but Commander POV MUST NOT see enemy 50 live, MUST NOT have any report yet (100 m messenger
    // takes ~34 s), and MUST NOT leak forward squad 2's private `target_id` or `contacts`.
    battle.step();
    battle.step();

    let fac_snap = battle.snapshot_for_viewer(&faction_viewer);
    assert!(
        fac_snap.units.iter().any(|u| u.id == 50),
        "Faction POV should see enemy 50 via forward squad"
    );

    let cmd_early = battle.snapshot_for_viewer(&cmd_viewer);
    assert!(
        !cmd_early.units.iter().any(|u| u.id == 50),
        "Commander POV must NOT show enemy 50 seen only by distant forward squad"
    );
    assert!(
        cmd_early.viewer_contacts.is_empty(),
        "Commander POV must NOT receive distant squad contact report before messenger delay"
    );
    let forward_in_cmd = unit_by_id(&cmd_early, 2);
    assert!(
        forward_in_cmd.target_id.is_none() && forward_in_cmd.contacts.is_empty(),
        "Commander POV must NOT leak distant friendly squad's live target_id or private contacts"
    );

    // Distance 100 m -> messenger delay ~ 2.0 + 100 / 3.1 = 34.3 s (~686 ticks).
    // Verify at 10 s (200 ticks): still not arrived!
    for _ in 0..200 {
        battle.step();
    }
    let cmd_mid = battle.snapshot_for_viewer(&cmd_viewer);
    assert!(
        !cmd_mid.units.iter().any(|u| u.id == 50),
        "enemy 50 still hidden behind wall from commander"
    );
    assert!(
        cmd_mid.viewer_contacts.is_empty(),
        "100 m messenger report must still be in transit at 10 s"
    );

    // Advance past 40 s (another 650 ticks -> ~42.6 s total): delayed report arrives as `Reported`,
    // `currently_seen = false`, with stale `age_seconds > 20.0`, while live enemy unit remains hidden.
    for _ in 0..650 {
        battle.step();
    }
    let cmd_late = battle.snapshot_for_viewer(&cmd_viewer);
    assert!(
        !cmd_late.units.iter().any(|u| u.id == 50),
        "live enemy unit must still be hidden from Commander POV behind wall"
    );
    let report = cmd_late
        .viewer_contacts
        .iter()
        .find(|c| c.enemy_id == 50)
        .expect("delayed messenger contact report for enemy 50 must arrive after ~34 s");
    assert_eq!(report.source, ContactSource::Reported);
    assert!(!report.currently_seen);
    assert!(
        report.age_seconds >= 25.0,
        "delivered 100 m messenger report should carry realistic age, got {:.1} s",
        report.age_seconds
    );
}

#[test]
fn commander_casualty_triggers_2ic_handover_with_disruption_lag_without_ending_battle() {
    let groups = vec![
        GroupDefinition {
            id: 1,
            name: "HQ".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
        GroupDefinition {
            id: 2,
            name: "1st Squad".into(),
            faction: 0,
            parent: Some(1),
            leader: Some(3),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
    ];
    let units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), Some(1)),
        soldier(2, 0, "fr-officer-1914", p(12.5, 20.5), Some(1)), // 2IC in HQ
        soldier(3, 0, "fr-infantry-1914", p(20.5, 20.5), Some(2)),
        soldier(4, 0, "fr-infantry-1914", p(20.5, 22.5), Some(2)),
        soldier(50, 1, "de-infantry-1914", p(180.5, 20.5), None),
    ];
    let mut scenario = base_officer_scenario(200, 40, groups, units, Some(1));
    scenario.map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let mut battle = Battle::new(scenario).expect("valid scenario");
    assert_eq!(battle.active_commander_id(), Some(1));

    // Kill commander 1 on tick 1 -> battle MUST NOT end; 2IC (unit 2) takes command with 4.0 s lag.
    battle.units_mut_for_test()[0].vitals.hp = 0.0;
    battle.step();

    assert!(
        !battle.is_finished(),
        "commander casualty must NOT end the battle while friendly troops survive"
    );
    assert_eq!(
        battle.active_commander_id(),
        Some(2),
        "2IC in commander's root group should succeed automatically"
    );
    let officer = battle.officer_snapshot().expect("officer snapshot");
    let handover = officer.last_handover.expect("handover event recorded");
    assert_eq!(handover.previous_commander_id, 1);
    assert_eq!(handover.new_commander_id, 2);
    let expected_lag = (transport::HANDOVER_DISRUPTION_SECONDS / STEP).round() as u32;
    assert_eq!(handover.disruption_until_tick, handover.tick + expected_lag);

    // Issue a voice-range group order during handover disruption -> extra disruption lag applies.
    let seq = battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 2 },
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .unwrap();
    battle.step();
    let officer2 = battle.officer_snapshot().expect("officer snapshot");
    let order = officer2
        .in_transit_orders
        .iter()
        .find(|o| o.seq == seq)
        .expect("order queued");
    assert!(
        order.deliver_tick >= handover.disruption_until_tick + 20,
        "order dispatched during 2IC handover must include disruption lag: deliver={}, until={}",
        order.deliver_tick,
        handover.disruption_until_tick
    );

    // Kill unit 2 as well -> subordinate squad leader (unit 3) succeeds next!
    battle.units_mut_for_test()[1].vitals.hp = 0.0;
    battle.step();
    assert_eq!(battle.active_commander_id(), Some(3));
    assert!(!battle.is_finished());
}

#[test]
fn replay_from_scenario_seed_and_order_log_is_bit_identical_and_rejects_invalid_orders() {
    let groups = vec![
        GroupDefinition {
            id: 10,
            name: "Blue Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
        GroupDefinition {
            id: 20,
            name: "Red Squad".into(),
            faction: 1,
            parent: None,
            leader: Some(50),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
    ];
    let units = vec![
        soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
        soldier(2, 0, "fr-infantry-1914", p(18.5, 18.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(18.5, 22.5), Some(10)),
        soldier(50, 1, "de-infantry-1914", p(75.5, 18.5), Some(20)),
        soldier(51, 1, "de-infantry-1914", p(75.5, 22.5), Some(20)),
    ];
    let scenario = base_officer_scenario(100, 40, groups, units, Some(1));

    let mut run1 = Battle::new(scenario.clone()).expect("valid scenario");
    // Invalid orders must be rejected explicitly without entering order_log.
    assert!(
        run1.queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 20 },
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .is_err(),
        "ordering enemy group must fail"
    );
    assert!(
        run1.queue_order(OrderInput {
            target: OrderTarget::CommanderSelf,
            payload: OrderPayload::CommanderMove {
                destination: p(500.0, 10.0),
                route: None,
            },
            plan: None,
        })
        .is_err(),
        "out-of-bounds destination must fail"
    );
    assert!(
        run1.queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::CommanderMove {
                destination: p(20.0, 20.0),
                route: None,
            },
            plan: None,
        })
        .is_err(),
        "CommanderMove targeting a Group must fail"
    );
    assert!(run1.order_log().is_empty());

    // Valid command sequence across distinct ticks.
    for tick in 0..160u32 {
        match tick {
            0 => {
                run1.queue_order(OrderInput {
                    target: OrderTarget::CommanderSelf,
                    payload: OrderPayload::CommanderMove {
                        destination: p(24.5, 20.5),
                        route: None,
                    },
                    plan: None,
                })
                .unwrap();
            }
            10 => {
                run1.queue_order(OrderInput {
                    target: OrderTarget::Group { group_id: 10 },
                    payload: OrderPayload::SetFormation {
                        formation: Formation::SkirmishLine,
                    },
                    plan: None,
                })
                .unwrap();
            }
            15 => {
                run1.queue_order(OrderInput {
                    target: OrderTarget::Group { group_id: 10 },
                    payload: OrderPayload::MoveAdvance {
                        destination: p(42.5, 20.5),
                        route: Some(RoutePreference::Protected),
                    },
                    plan: None,
                })
                .unwrap();
            }
            40 => {
                run1.queue_order(OrderInput {
                    target: OrderTarget::Group { group_id: 10 },
                    payload: OrderPayload::FireOnBeatenZone {
                        center: p(75.5, 20.5),
                        radius: 6.0,
                    },
                    plan: None,
                })
                .unwrap();
            }
            _ => {}
        }
        run1.step();
    }
    let log = run1.order_log().to_vec();
    assert_eq!(log.len(), 4);
    let snap1 = run1.snapshot();

    // Replay purely from (scenario, seed, order_log): every snapshot field must match bit-for-bit.
    let mut run2 = Battle::new(scenario).expect("valid replay scenario");
    let mut log_cursor = 0usize;
    for _ in 0..160u32 {
        while log_cursor < log.len() && log[log_cursor].issued_tick == run2.tick() {
            let entry = &log[log_cursor];
            run2.queue_order(OrderInput {
                target: entry.target,
                payload: entry.payload,
                plan: None,
            })
            .unwrap();
            log_cursor += 1;
        }
        run2.step();
    }
    let snap2 = run2.snapshot();
    assert_eq!(
        serde_json::to_string(&snap1).unwrap(),
        serde_json::to_string(&snap2).unwrap(),
        "replaying from (scenario, seed, order_log) must be bit-identical"
    );
}

#[test]
fn officer_mode_validation_rejects_invalid_configs_and_vanilla_rejects_orders() {
    let mut s = base_officer_scenario(
        40,
        40,
        vec![],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 10.5), None),
            soldier(2, 1, "de-infantry-1914", p(30.5, 10.5), None),
        ],
        Some(2), // belongs to enemy faction 1!
    );
    let val = validate_scenario(&s, true);
    assert!(!val.valid);
    assert!(val
        .issues
        .iter()
        .any(|i| i.code == IssueCode::InvalidOfficerMode));

    // Unknown faction also fails validation.
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: 99,
        commander_unit_id: None,
        allow_all_seeing_viewer: false,
    });
    assert!(!validate_scenario(&s, true).valid);

    // Non-Officer-Mode (Vanilla Skirmish) rejects queue_order cleanly.
    s.officer_mode = None;
    let mut vanilla = Battle::new(s).expect("valid vanilla scenario");
    assert!(vanilla.officer_snapshot().is_none());
    assert!(vanilla
        .queue_order(OrderInput {
            target: OrderTarget::CommanderSelf,
            payload: OrderPayload::Hold { position: None },
            plan: None,
        })
        .is_err());
    let _ = catalog(); // ensure catalog compiles cleanly in test module
}
