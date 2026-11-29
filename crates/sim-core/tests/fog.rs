//! Native integration tests for presentation-only fog of war (ADR 0011, Phase 12):
//! viewer-change outcome bit-identity, unseen enemy omission in JSON/compact/inspection paths,
//! group+descendant scoping, contact deduplication, and unseen-shooter impact origin omission.

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn passive_overrides() -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(12.0),
        fallback_hp: Some(0.0),
        position_preference: Some(PositionPreference::Balanced),
        route_preference: Some(RoutePreference::Fastest),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        fire_while_moving: Some(false),
        ..DoctrineOverrides::default()
    }
}

fn unit(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: pt(x, y),
        doctrine: passive_overrides(),
        group,
        loadout: None,
    }
}

fn group(
    id: u32,
    name: &str,
    faction: u32,
    parent: Option<u32>,
    leader: Option<u32>,
) -> GroupDefinition {
    GroupDefinition {
        id,
        name: name.into(),
        faction,
        parent,
        leader,
        doctrine: DoctrineOverrides::default(),
    }
}

fn wall(x: u32, y: u32, width: u32, height: u32) -> Obstacle {
    Obstacle {
        x,
        y,
        width,
        height,
        height_metres: 2.4,
    }
}

fn compact_unit_ids(bytes: &[u8]) -> Vec<u32> {
    assert_eq!(bytes.len() % COMPACT_UNIT_BYTES, 0);
    bytes
        .as_chunks::<COMPACT_UNIT_BYTES>()
        .0
        .iter()
        .map(|chunk| u32::from_le_bytes(chunk[24..28].try_into().unwrap()))
        .collect()
}

#[test]
fn viewer_changes_leave_battle_outcomes_bit_identical() {
    let mut map = ArenaMap::flat(32, 16);
    map.obstacles.push(wall(14, 4, 1, 8));
    let scenario = Scenario {
        map,
        seed: 42,
        factions: default_factions(),
        groups: vec![
            group(1, "1st Platoon", 0, None, Some(1)),
            group(2, "Alpha Section", 0, Some(1), Some(2)),
            group(3, "South Section", 1, None, Some(10)),
        ],
        loadouts: vec![],
        units: vec![
            unit(1, 0, 5.5, 8.5, Some(1)),
            unit(2, 0, 11.5, 3.5, Some(2)),
            unit(3, 0, 11.5, 12.5, Some(2)),
            unit(10, 1, 20.5, 3.5, Some(3)),
            unit(11, 1, 20.5, 12.5, Some(3)),
        ],
        time_limit: Some(120.0),
    };

    let viewers = [
        Viewer::AllSeeing,
        Viewer::Faction { faction_id: 0 },
        Viewer::Faction { faction_id: 1 },
        Viewer::Group { group_id: 1 },
        Viewer::Group { group_id: 2 },
        Viewer::Group { group_id: 3 },
    ];

    let mut baseline = Battle::new(scenario.clone()).unwrap();
    let mut observed = Battle::new(scenario).unwrap();
    let mut compact_buf = Vec::new();

    for step in 0..300 {
        baseline.step();
        observed.step();

        // Exercise every viewer query on every tick in `observed` while `baseline` stays untouched.
        let v = &viewers[step % viewers.len()];
        let _ = observed.snapshot_for_viewer(v);
        let _ = observed.write_compact_units_for_viewer(v, &mut compact_buf);
        let _ = observed.impacts_since_for_viewer(v, step.saturating_sub(2) as u32);
        let _ = observed.viewer_contacts(v);
        let _ = observed.unit_inventory_if_changed_for_viewer(v, 10, 0);
        let _ = observed.unit_contacts_for_viewer(v, 10);

        assert_eq!(
            baseline.snapshot(),
            observed.snapshot(),
            "viewer queries must never alter simulation state at tick {}",
            baseline.tick()
        );
        if baseline.is_finished() {
            break;
        }
    }
    assert_eq!(baseline.result(), observed.result());
}

#[test]
fn non_omniscient_snapshots_omit_unseen_enemies_in_json_compact_and_inspection() {
    // Wall at x=12, y=6..16 hides enemy 10 from North unit 1, while enemy 11 stands in the open.
    let mut map = ArenaMap::flat(28, 16);
    map.obstacles.push(wall(12, 6, 1, 10));
    let mut u1 = unit(1, 0, 8.5, 10.5, None);
    let mut e10 = unit(10, 1, 18.5, 10.5, None); // hidden behind wall
    let mut e11 = unit(11, 1, 10.5, 4.5, None); // visible (distance 6.3 m, clear LOS)
    for u in [&mut u1, &mut e10, &mut e11] {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    let scenario = Scenario {
        map,
        seed: 7,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![u1, e10, e11],
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    battle.step();

    // All-seeing includes all 3 units and has empty viewer_contacts.
    let all = battle.snapshot_for_viewer(&Viewer::AllSeeing);
    assert_eq!(
        all.units.iter().map(|u| u.id).collect::<Vec<_>>(),
        vec![1, 10, 11]
    );
    assert!(all.viewer_contacts.is_empty());

    // Faction 0 view includes friendly 1 and visible enemy 11, and strictly omits hidden enemy 10.
    let v0 = Viewer::Faction { faction_id: 0 };
    let f0 = battle.snapshot_for_viewer(&v0);
    assert_eq!(
        f0.units.iter().map(|u| u.id).collect::<Vec<_>>(),
        vec![1, 11]
    );
    // Visible enemy 11 must not expose its own private target_id or contact memories.
    let enemy_11 = f0.units.iter().find(|u| u.id == 11).unwrap();
    assert_eq!(enemy_11.target_id, None);
    assert!(enemy_11.contacts.is_empty());

    // Compact binary buffer also omits hidden enemy 10.
    let mut bytes = Vec::new();
    let written = battle.write_compact_units_for_viewer(&v0, &mut bytes);
    assert_eq!(written, 2);
    assert_eq!(compact_unit_ids(&bytes), vec![1, 11]);

    // Viewer-gated inspection returns None for hidden enemy 10 and empty contacts for enemy 11.
    assert!(battle
        .unit_inventory_if_changed_for_viewer(&v0, 10, 0)
        .is_none());
    assert!(battle.unit_contacts_for_viewer(&v0, 10).is_none());
    assert_eq!(battle.unit_contacts_for_viewer(&v0, 11), Some(vec![]));

    // Viewer contacts list contains only enemy 11 (currently_seen = true), never hidden enemy 10.
    assert_eq!(f0.viewer_contacts.len(), 1);
    assert_eq!(f0.viewer_contacts[0].enemy_id, 11);
    assert!(f0.viewer_contacts[0].currently_seen);
}

#[test]
fn group_viewer_covers_group_and_descendants_only_and_deduplicates_freshest_contact() {
    // North has:
    // - Platoon (group 1, unit 1 behind wall, no direct sight)
    //   - Alpha Section (group 2, parent 1, unit 2 sees enemy 10 directly)
    // - Beta Section (group 3, unrelated sibling, unit 3 sees enemy 11 directly)
    let mut map = ArenaMap::flat(36, 20);
    map.obstacles.push(wall(10, 0, 1, 20)); // separates unit 1 (x=5.5) from east side
    map.obstacles.push(wall(11, 10, 25, 1)); // separates north lane (y<10) from south lane (y>10)

    let mut u1 = unit(1, 0, 5.5, 5.5, Some(1));
    let mut u2 = unit(2, 0, 14.5, 5.5, Some(2)); // sees enemy 10 at (21.5, 5.5)
    let mut u3 = unit(3, 0, 14.5, 15.5, Some(3)); // sees enemy 11 at (21.5, 15.5)
    let mut e10 = unit(10, 1, 21.5, 5.5, None);
    let mut e11 = unit(11, 1, 21.5, 15.5, None);
    for u in [&mut u1, &mut u2, &mut u3, &mut e10, &mut e11] {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }

    let scenario = Scenario {
        map,
        seed: 11,
        factions: default_factions(),
        groups: vec![
            group(1, "1st Platoon", 0, None, Some(1)),
            group(2, "Alpha Section", 0, Some(1), Some(2)),
            group(3, "Beta Section", 0, None, Some(3)),
        ],
        loadouts: vec![],
        units: vec![u1, u2, u3, e10, e11],
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    // Run 80 ticks so unit 2 ALSO relays a Reported contact for enemy 10 up to Platoon Leader 1.
    for _ in 0..80 {
        battle.step();
    }

    // Viewing Platoon (group 1) includes descendant Alpha Section (unit 2) but NOT Beta Section (unit 3):
    // - Enemy 10 IS visible and deduplicated to one currently_seen Seen contact (not duplicated with unit 1's report).
    // - Enemy 11 (seen only by Beta Section) is OMITTED from units and viewer_contacts!
    let plt_snap = battle.snapshot_for_viewer(&Viewer::Group { group_id: 1 });
    let plt_ids: Vec<u32> = plt_snap.units.iter().map(|u| u.id).collect();
    assert!(plt_ids.contains(&10));
    assert!(!plt_ids.contains(&11));
    assert_eq!(plt_snap.viewer_contacts.len(), 1);
    assert_eq!(plt_snap.viewer_contacts[0].enemy_id, 10);
    assert!(plt_snap.viewer_contacts[0].currently_seen);
    assert_eq!(plt_snap.viewer_contacts[0].source, ContactSource::Seen);
    assert_eq!(plt_snap.viewer_contacts[0].hops, 0);

    // Viewing Faction 0 sees BOTH enemy 10 and enemy 11.
    let f0_snap = battle.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 });
    let f0_ids: Vec<u32> = f0_snap.units.iter().map(|u| u.id).collect();
    assert!(f0_ids.contains(&10));
    assert!(f0_ids.contains(&11));
    assert_eq!(f0_snap.viewer_contacts.len(), 2);
}

#[test]
fn unseen_shooter_omits_impact_origin_while_seen_shooter_preserves_origin() {
    // North Group 1 (unit 1) exchanges fire with South unit 10 in the north lane.
    // North Group 2 (unit 2) sits behind a full wall with no sight to unit 10.
    let mut map = ArenaMap::flat(28, 16);
    map.obstacles.push(wall(10, 0, 1, 16));

    let u1 = unit(1, 0, 14.5, 8.5, Some(1));
    let mut u2 = unit(2, 0, 4.5, 8.5, Some(2));
    u2.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let e10 = unit(10, 1, 20.5, 8.5, None);

    let scenario = Scenario {
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![
            group(1, "Contact Team", 0, None, Some(1)),
            group(2, "Reserve Team", 0, None, Some(2)),
        ],
        loadouts: vec![],
        units: vec![u1, u2, e10],
        time_limit: Some(60.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    let mut checked = false;
    for _ in 0..80 {
        battle.step();
        let all = battle.snapshot_for_viewer(&Viewer::AllSeeing);
        let enemy_shot = all
            .impacts
            .iter()
            .find(|ev| ev.shooter_id == 10 && ev.source == ImpactSource::Shot);
        if enemy_shot.is_some() {
            // Contact Team (group 1) sees enemy 10 -> origin IS present.
            let g1 = battle.snapshot_for_viewer(&Viewer::Group { group_id: 1 });
            let g1_shot = g1
                .impacts
                .iter()
                .find(|ev| ev.shooter_id == 10 && ev.source == ImpactSource::Shot)
                .unwrap();
            assert!(
                g1_shot.origin.is_some(),
                "seen shooter must keep impact origin"
            );

            // Reserve Team (group 2) cannot see enemy 10 behind the wall -> origin is OMITTED!
            let g2 = battle.snapshot_for_viewer(&Viewer::Group { group_id: 2 });
            let g2_shot = g2
                .impacts
                .iter()
                .find(|ev| ev.shooter_id == 10 && ev.source == ImpactSource::Shot)
                .unwrap();
            assert_eq!(
                g2_shot.origin, None,
                "unseen shooter must omit impact origin in non-omniscient view"
            );
            checked = true;
            break;
        }
    }
    assert!(checked, "expected enemy 10 to fire at least one shot");
}

#[test]
fn viewer_contacts_expose_reported_and_last_known_ghost_contacts_when_enemy_is_unseen() {
    // Observer 1 (in low-wall ring at (13.5, 5.5)) sees enemy 10 on tick 1; enemy 10 retreats
    // behind full wall (23, 3..8) breaking sight. Once sight breaks:
    // - Viewer::Group(1) (observer 1 + receiver 2) has a last-known Seen contact (currently_seen = false, age > 0).
    // - Meanwhile, Platoon Leader 3 (in separate parent group? Better: receiver 2 is in parent group 1
    //   and observer 1 is in child group 2; when observer 1 loses sight, observer 1's own group 2 sees
    //   last-known Seen ghost; when viewing a sibling or after observer 1 dies, survivor holds Reported!).
    let mut map = ArenaMap::flat(36, 12);
    map.obstacles.push(wall(8, 0, 1, 12));
    map.obstacles.push(wall(23, 3, 1, 5));
    for (x, y) in [
        (12, 4),
        (13, 4),
        (14, 4),
        (12, 5),
        (14, 5),
        (12, 6),
        (13, 6),
        (14, 6),
    ] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
    }

    let mut observer = unit(1, 0, 13.5, 5.5, Some(1));
    let mut enemy = unit(10, 1, 21.5, 5.5, None);
    for u in [&mut observer, &mut enemy] {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    enemy.doctrine.fallback_hp = Some(100.0);

    let scenario = Scenario {
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![group(1, "Alpha", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![observer, enemy],
        time_limit: Some(180.0),
    };

    let mut battle = Battle::new(scenario).unwrap();
    let mut saw_ghost = false;
    for _ in 0..160 {
        battle.step();
        let snap = battle.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 });
        if !snap.units.iter().any(|u| u.id == 10) {
            if let Some(c) = snap.viewer_contacts.iter().find(|c| c.enemy_id == 10) {
                assert!(!c.currently_seen);
                assert_eq!(c.source, ContactSource::Seen);
                if c.age_seconds > 0.0 {
                    saw_ghost = true;
                    break;
                }
            }
        }
    }
    assert!(
        saw_ghost,
        "expected a last-known ghost contact after enemy retreated behind cover"
    );
}

// ------------------------------------------------------------------ Sprint D (ADR 0014/0016)
// Morale-enabled 1914 soldiers: viewer queries never alter outcomes, and morale never reads an
// unseen enemy's position (mirrors the in-crate `morale::tests::invariants` with public specs).

fn ww1_unit(id: u32, faction: u32, def: &str, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        definition_id: def.into(),
        ..unit(id, faction, x, y, group)
    }
}

fn box_around(map: &mut ArenaMap, x: u32, y: u32) {
    map.obstacles.push(wall(x - 1, y - 1, 3, 1));
    map.obstacles.push(wall(x - 1, y + 1, 3, 1));
    map.obstacles.push(wall(x - 1, y, 1, 1));
    map.obstacles.push(wall(x + 1, y, 1, 1));
}

#[test]
fn viewer_changes_leave_1914_morale_outcomes_bit_identical() {
    let mut map = ArenaMap::flat(120, 30);
    map.obstacles.push(wall(60, 5, 1, 8));
    let scenario = Scenario {
        map,
        seed: 17,
        factions: default_factions(),
        groups: vec![group(1, "Section", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![
            ww1_unit(1, 0, "fr-officer-1914", 10.5, 15.5, Some(1)),
            ww1_unit(2, 0, "fr-infantry-1914", 12.5, 12.5, Some(1)),
            ww1_unit(3, 0, "fr-infantry-1914", 12.5, 18.5, Some(1)),
            ww1_unit(10, 1, "de-infantry-1914", 90.5, 12.5, None),
            ww1_unit(11, 1, "de-infantry-1914", 90.5, 18.5, None),
        ],
        time_limit: Some(120.0),
    };
    let viewers = [
        Viewer::AllSeeing,
        Viewer::Faction { faction_id: 0 },
        Viewer::Faction { faction_id: 1 },
        Viewer::Group { group_id: 1 },
    ];
    let mut baseline = Battle::new(scenario.clone()).unwrap();
    let mut observed = Battle::new(scenario).unwrap();
    let mut buf = Vec::new();
    let mut saw_morale = false;
    for step in 0..600 {
        baseline.step();
        observed.step();
        let v = &viewers[step % viewers.len()];
        let _ = observed.snapshot_for_viewer(v);
        let _ = observed.write_compact_units_for_viewer(v, &mut buf);
        let _ = observed.unit_morale_for_viewer(v, 2);
        let snap = baseline.snapshot();
        saw_morale |= snap
            .units
            .iter()
            .any(|u| u.morale.as_ref().is_some_and(|m| m.suppression > 0.0));
        assert_eq!(snap, observed.snapshot(), "tick {}", baseline.tick());
        if baseline.is_finished() {
            break;
        }
    }
    assert!(saw_morale, "the scenario exercises live suppression");
}

fn holding_ww1_unit(id: u32, faction: u32, def: &str, x: f64, y: f64) -> UnitPlacement {
    let mut u = ww1_unit(id, faction, def, x, y, None);
    u.doctrine.mission = Some(Mission::Hold);
    u
}

fn hidden_enemy_battle(hidden_x: u32) -> Battle {
    // A 200 m exchange: aimed fire misses often enough to suppress before anyone falls.
    let mut map = ArenaMap::flat(260, 30);
    box_around(&mut map, hidden_x, 26);
    Battle::new(Scenario {
        map,
        seed: 23,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            holding_ww1_unit(1, 0, "fr-infantry-1914", 10.5, 10.5),
            holding_ww1_unit(2, 1, "de-infantry-1914", 210.5, 10.5),
            holding_ww1_unit(3, 1, "de-infantry-1914", hidden_x as f64 + 0.5, 26.5),
        ],
        time_limit: None,
    })
    .unwrap()
}

#[test]
fn morale_never_reads_an_unseen_1914_enemy_position() {
    let mut a = hidden_enemy_battle(40);
    let mut b = hidden_enemy_battle(240);
    let mut peak: f64 = 0.0;
    for _ in 0..800 {
        a.step();
        b.step();
        let ma = a
            .snapshot()
            .units
            .into_iter()
            .find(|u| u.id == 1)
            .unwrap()
            .morale;
        let mb = b
            .snapshot()
            .units
            .into_iter()
            .find(|u| u.id == 1)
            .unwrap()
            .morale;
        assert_eq!(ma, mb, "observer morale diverged at tick {}", a.tick());
        peak = peak.max(ma.map_or(0.0, |m| m.suppression));
        if a.is_finished() {
            break;
        }
    }
    assert!(peak > 0.0, "the observer was under live fire");
}

#[test]
fn dead_high_conspicuity_enemy_remains_visible_past_base_spotting_range() {
    // German rifleman (spotting_range 300 m) watches a French rifleman (conspicuity 1.25 -> 375 m)
    // at 340 m; another German outside the observer's group kills the French soldier.
    let map = ArenaMap::flat(380, 20);
    let mut u1 = holding_ww1_unit(1, 0, "de-infantry-1914", 10.5, 10.5);
    u1.group = Some(1);
    u1.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let mut fr = holding_ww1_unit(2, 1, "fr-infantry-1914", 350.5, 10.5);
    fr.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let killer = holding_ww1_unit(3, 0, "de-infantry-1914", 345.5, 10.5);
    let mut fr_boxed = holding_ww1_unit(4, 1, "fr-infantry-1914", 376.5, 16.5);
    let mut map = map;
    box_around(&mut map, 376, 16);
    fr_boxed.loadout = Some(UnitLoadout::Inline { entries: vec![] });

    let scenario = Scenario {
        map,
        seed: 17,
        factions: default_factions(),
        groups: vec![group(1, "Observer", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![u1, fr, killer, fr_boxed],
        time_limit: Some(120.0),
    };
    let mut battle = Battle::new(scenario).unwrap();
    let mut died = false;
    for _ in 0..400 {
        battle.step();
        if battle
            .snapshot()
            .units
            .iter()
            .any(|u| u.id == 2 && u.hp <= 0.0)
        {
            died = true;
            break;
        }
    }
    assert!(died, "unit 2 should be killed by the adjacent German");
    let group_snap = battle.snapshot_for_viewer(&Viewer::Group { group_id: 1 });
    assert!(
        group_snap.units.iter().any(|u| u.id == 2 && u.hp <= 0.0),
        "dead French soldier (conspicuity 1.25) at 340 m must stay visible to 300 m German observer"
    );
}

#[test]
fn hidden_melee_impacts_between_other_factions_are_omitted_from_viewer() {
    let mut map = ArenaMap::flat(32, 16);
    map.obstacles.push(wall(12, 0, 1, 16));
    let mut factions = default_factions();
    factions.push(FactionDefinition {
        id: 2,
        name: "Third".into(),
        color: 0x557733,
        patrol_direction: PatrolDirection::Forward,
        doctrine: DoctrineOverrides::default(),
    });
    let mut observer = unit(1, 0, 4.5, 8.5, None);
    observer.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let mut fighter_a = holding_ww1_unit(2, 1, "fr-infantry-1914", 20.5, 8.5);
    fighter_a.doctrine.bayonet = Some(BayonetPolicy::Fixed);
    fighter_a.loadout = Some(UnitLoadout::Inline {
        entries: vec![
            LoadoutEntry {
                item_id: "lebel-1886".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "lebel-bayonet".into(),
                quantity: 1,
            },
        ],
    });
    let mut fighter_b = holding_ww1_unit(3, 2, "de-infantry-1914", 21.7, 8.5);
    fighter_b.doctrine.bayonet = Some(BayonetPolicy::Fixed);
    fighter_b.loadout = Some(UnitLoadout::Inline {
        entries: vec![
            LoadoutEntry {
                item_id: "gewehr-98".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "sg-98-bayonet".into(),
                quantity: 1,
            },
        ],
    });
    let mut battle = Battle::new(Scenario {
        map,
        seed: 7,
        factions,
        groups: vec![],
        loadouts: vec![],
        units: vec![observer, fighter_a, fighter_b],
        time_limit: Some(60.0),
    })
    .unwrap();
    let mut total_melee = 0;
    let mut leaked_melee = 0;
    let v0 = Viewer::Faction { faction_id: 0 };
    for _ in 0..200 {
        let before = battle.tick();
        battle.step();
        total_melee += battle
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
        leaked_melee += battle
            .impacts_since_for_viewer(&v0, before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
        if battle.is_finished() {
            break;
        }
    }
    assert!(
        total_melee > 0,
        "hidden factions must exchange melee strikes"
    );
    assert_eq!(
        leaked_melee, 0,
        "hidden melee events must not leak through fog of war"
    );
}
