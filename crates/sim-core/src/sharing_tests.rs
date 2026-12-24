//! Tests for `sharing`: an own sighting supersedes a same-age or older report and reports expire,
//! sharing changes nothing for ungrouped units, high group ids do not break the cadence, and word
//! of every enemy gets through however many there are.

use crate::{
    definitions::{catalog, default_unit_spec, TUNING},
    types::*,
    unit::{ContactReport, PerceptionMemory},
    Battle,
};

#[test]
fn own_sighting_supersedes_same_or_older_report_and_respects_expiry() {
    let mut mem = PerceptionMemory::default();
    let body = crate::unit::Body::upright(default_unit_spec());
    let seen_pos = Point { x: 10.0, y: 5.0 };
    let reported_pos = Point { x: 11.0, y: 5.0 };
    let report = |enemy_id, position, observed_tick, hops, error_radius| ContactReport {
        enemy_id,
        enemy_faction: 1,
        position,
        body,
        observed_tick,
        hops,
        error_radius,
    };

    // Direct sighting at tick 50.
    mem.update_observations(50, &[(9, 1, seen_pos, body, 50)]);
    assert_eq!(mem.threats().len(), 1);
    assert_eq!(mem.threats()[0].source, ContactSource::Seen);
    assert_eq!(mem.threats()[0].hops, 0);

    // Lose direct sight at tick 51; memory remains Seen(tick=50).
    mem.update_observations(51, &[]);
    // Report with same observed_tick (50) or older (40) must NOT supersede own Seen sighting.
    assert!(!mem.receive_report(60, &report(9, reported_pos, 50, 1, 1.5)));
    assert!(!mem.receive_report(60, &report(9, reported_pos, 40, 1, 1.5)));
    assert_eq!(mem.threats()[0].source, ContactSource::Seen);
    assert_eq!(mem.threats()[0].position, seen_pos);

    // Strictly fresher report (observed_tick = 55 > 50) updates stale memory to Reported.
    assert!(mem.receive_report(60, &report(9, reported_pos, 55, 2, 3.0)));
    assert_eq!(mem.threats()[0].source, ContactSource::Reported);
    assert_eq!(mem.threats()[0].hops, 2);
    assert_eq!(mem.threats()[0].position, reported_pos);

    // Same observed_tick with fewer hops (1 < 2) improves the report.
    assert!(mem.receive_report(61, &report(9, seen_pos, 55, 1, 1.5)));
    assert_eq!(mem.threats()[0].hops, 1);

    // Already-expired report is ignored.
    let expired_tick = 61 + TUNING.memory_expiry_ticks + 1;
    assert!(!mem.receive_report(expired_tick, &report(10, reported_pos, 55, 1, 1.5)));
    assert!(mem.threats().iter().all(|m| m.id != 10));

    // Own sighting at tick 62 immediately supersedes Reported back to Seen(hops=0).
    mem.update_observations(62, &[(9, 1, seen_pos, body, 62)]);
    assert_eq!(mem.threats()[0].source, ContactSource::Seen);
    assert_eq!(mem.threats()[0].hops, 0);
    assert_eq!(mem.threats()[0].error_radius, 0.0);
}

#[test]
fn ungrouped_battle_is_identical_with_sharing_on_and_off() {
    let cat = catalog();
    let scenario = Scenario {
        seed: 17,
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(
            cat.maps[0].map.clone(),
            vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 4.5, y: 6.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 4.5, y: 12.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 3,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 27.5, y: 6.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 4,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 27.5, y: 12.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        )
    };

    let mut on = Battle::new(scenario.clone()).unwrap();
    let mut off = Battle::new(scenario).unwrap();
    off.set_sharing_enabled(false);

    for _ in 0..300 {
        on.step();
        off.step();
        assert_eq!(on.snapshot(), off.snapshot());
        if on.is_finished() {
            break;
        }
    }
}

#[test]
fn high_group_id_dispatch_does_not_overflow_or_wrap_cadence() {
    let mut map = ArenaMap::flat(32, 16);
    map.obstacles.push(Obstacle {
        x: 10,
        y: 0,
        width: 1,
        height: 16,
        height_metres: 3.0,
    });
    let high_group = u32::MAX;
    let mut u1 = UnitPlacement {
        id: 1,
        faction: 0,
        definition_id: "infantry".into(),
        position: Point { x: 5.5, y: 5.5 },
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..DoctrineOverrides::default()
        },
        group: Some(high_group),
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let mut u2 = u1.clone();
    u2.id = 2;
    u2.position = Point { x: 14.5, y: 5.5 };
    let mut enemy = u1.clone();
    enemy.id = 10;
    enemy.faction = 1;
    enemy.group = None;
    enemy.position = Point { x: 22.5, y: 5.5 };
    u1.position = Point { x: 5.5, y: 5.5 };

    let scenario = Scenario {
        seed: 9,
        groups: vec![GroupDefinition {
            id: high_group,
            name: "High ID Group".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(map, vec![u1, u2, enemy])
    };
    let mut battle = Battle::new(scenario).unwrap();
    // Advance past several sharing intervals + report delivery delay; must not overflow u32.
    for _ in 0..80 {
        battle.step();
    }
    let snap = battle.snapshot();
    let listener = snap.units.iter().find(|u| u.id == 1).unwrap();
    assert!(
        listener
            .contacts
            .iter()
            .any(|c| c.enemy_id == 10 && c.source == ContactSource::Reported),
        "expected report relayed cleanly for group_id = u32::MAX"
    );
}

#[test]
fn word_of_every_enemy_gets_through_however_many_a_comrade_sees() {
    let man = |id, x| {
        let at = Point { x, y: 10.5 };
        crate::test_builders::hold_soldier(id, 0, "fr-infantry-1914", at, Some(10))
    };
    let mut map = ArenaMap::flat(60, 40);
    map.patrol.clear();
    map.obstacles.push(Obstacle {
        x: 0,
        y: 30,
        width: 60,
        height: 1,
        height_metres: 4.0,
    });
    let hidden = Point { x: 10.5, y: 38.5 };
    let hidden = crate::test_builders::hold_soldier(3, 1, "de-infantry-1914", hidden, None);
    let mut battle = Battle::new(Scenario {
        groups: vec![GroupDefinition {
            id: 10,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        ..crate::test_builders::scenario(map, vec![man(1, 10.5), man(2, 14.5), hidden])
    })
    .unwrap();
    // Soldier 1 keeps a hundred enemies in view for five seconds.
    let body = crate::unit::Body::upright(default_unit_spec());
    for _ in 0..100 {
        let observed_tick = battle.tick();
        for enemy_id in 1000..1100 {
            let seen = ContactReport {
                enemy_id,
                enemy_faction: 1,
                position: Point { x: 30.5, y: 5.5 },
                body,
                observed_tick,
                hops: 0,
                error_radius: 0.0,
            };
            let watcher = &mut battle.units_mut_for_test()[0];
            watcher.perception.receive_report(observed_tick, &seen);
        }
        battle.step();
    }
    let told = battle.units_for_test()[1].perception.threats().len();
    assert_eq!(told, 100);
}
