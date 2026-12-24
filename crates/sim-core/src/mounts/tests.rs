//! Native behavioral tests for crew-served heavy machine guns, real mounts, malfunctions,
//! crew replacement, relocation, enemy capture, and fog-of-war privacy (ADR 0022).

use super::*;
use crate::{catalog, default_factions, Battle};

pub(super) fn crew_unit(
    id: u32,
    faction: u32,
    definition_id: &str,
    position: Point,
    group: Option<u32>,
    proficiencies: Vec<WeaponProficiency>,
) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: definition_id.into(),
        position,
        group,
        proficiencies: (!proficiencies.is_empty()).then_some(proficiencies),
        ..Default::default()
    }
}

pub(super) fn mg_scenario(
    map: ArenaMap,
    seed: u32,
    units: Vec<UnitPlacement>,
    groups: Vec<GroupDefinition>,
    emplaced_weapons: Vec<EmplacedWeaponPlacement>,
    officer_mode: Option<OfficerModeConfig>,
) -> Scenario {
    let mut factions = default_factions();
    factions[0].doctrine.mission = Some(Mission::Hold);
    factions[0].doctrine.fallback_hp = Some(0.0);
    factions[1].doctrine.mission = Some(Mission::Patrol);
    factions[1].doctrine.fallback_hp = Some(0.0);
    Scenario {
        seed,
        factions,
        groups,
        emplaced_weapons,
        officer_mode,
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(map, units)
    }
}

#[test]
fn catalog_lists_mg_08_st_etienne_and_heavy_mg_crew_definitions() {
    let cat = catalog();
    let mg08 = cat
        .emplaced_weapons
        .iter()
        .find(|m| m.id == "mg-08")
        .expect("mg-08 in catalog");
    let st = cat
        .emplaced_weapons
        .iter()
        .find(|m| m.id == "st-etienne-1907")
        .expect("st-etienne-1907 in catalog");
    assert!(mg08.water_cooled && !st.water_cooled);
    assert_eq!((mg08.feed_capacity, st.feed_capacity), (250, 24));
    assert!(cat.units.iter().any(|u| u.id == "de-mg-crew-1914"
        && u.default_proficiencies
            .contains(&WeaponProficiency::HeavyMg)));
    assert!(cat.units.iter().any(|u| u.id == "fr-mg-crew-1914"
        && u.default_proficiencies
            .contains(&WeaponProficiency::HeavyMg)));
}

#[test]
fn mg_08_grazing_bursts_suppress_and_inflict_casualties_on_advancing_infantry() {
    let mut map = ArenaMap::flat(260, 40);
    map.patrol = vec![Point { x: 20.5, y: 20.5 }, Point { x: 220.5, y: 20.5 }];
    let mut units = vec![
        crew_unit(
            1,
            0,
            "de-mg-crew-1914",
            Point { x: 20.5, y: 20.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "de-mg-crew-1914",
            Point { x: 19.5, y: 21.3 },
            Some(1),
            vec![],
        ),
    ];
    for k in 0..8u32 {
        units.push(crew_unit(
            10 + k,
            1,
            "fr-infantry-1914",
            Point {
                x: 180.5,
                y: 12.5 + k as f64 * 2.2,
            },
            None,
            vec![],
        ));
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG 08 Team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        standing_plan: None,
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 20.5, y: 20.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    // Seed 8: on seed 7 the gun's first rounds down half the section, which breaks before 12
    // rounds are fired.
    let mut sc = mg_scenario(map, 8, units, groups, mounts, None);
    sc.factions[1].patrol_direction = PatrolDirection::Reverse;
    sc.factions[1].doctrine.engagement_distance = Some(40.0);

    let mut battle = Battle::new(sc).expect("mg scenario starts");
    // The crews and their enemies know each other from the opening: this tests fire, not
    // identification (`recognition.rs`).
    battle.identify_all_for_test();
    let mut saw_pinned = false;
    // Rounds leave the gun one per tick at most, at its cyclic cadence (ADR 0029): track the
    // longest burst, counting rounds no more than 3 ticks apart as one burst.
    let (mut most_in_a_tick, mut run, mut longest_run, mut last_round_tick) = (0, 0, 0, 0);
    for _ in 0..400 {
        let fired = battle.mounts_for_test()[0].shots_fired;
        battle.step();
        let new_rounds = battle.mounts_for_test()[0].shots_fired - fired;
        if new_rounds > 0 {
            let t = battle.tick();
            run = if run > 0 && t - last_round_tick <= 3 {
                run + new_rounds
            } else {
                new_rounds
            };
            (last_round_tick, most_in_a_tick) = (t, most_in_a_tick.max(new_rounds));
            longest_run = longest_run.max(run);
        }
        if battle
            .units_for_test()
            .iter()
            .any(|u| u.placement.faction == 1 && u.morale.as_ref().is_some_and(|m| m.pinned))
        {
            saw_pinned = true;
        }
        if battle.is_finished() {
            break;
        }
    }
    let snap = battle.snapshot();
    assert_eq!(snap.emplaced_weapons.len(), 1);
    // A burst stops when its target falls rather than spending its rounds on a fallen man
    // (ADR 0029), so the attackers break on fewer rounds than whole 6-round bursts would fire.
    assert!(
        snap.emplaced_weapons[0].shots_fired >= 12,
        "MG 08 should fire sustained multi-round bursts, got {}",
        snap.emplaced_weapons[0].shots_fired
    );
    assert_eq!(
        most_in_a_tick, 1,
        "a burst fires one round per tick at most"
    );
    assert!(
        longest_run >= 3,
        "MG 08 should fire bursts of 3+ rounds over separate ticks, longest {longest_run}"
    );
    assert!(
        saw_pinned,
        "MG 08 grazing fire should pin open-field attackers"
    );
    let attackers_hit = snap
        .units
        .iter()
        .filter(|u| u.faction == 1 && u.hp.unwrap() < 100.0)
        .count();
    assert!(
        attackers_hit >= 4,
        "MG 08 bursts should wound or kill advancing troops, hit {attackers_hit}"
    );
}

#[test]
fn loader_replaces_fallen_gunner_after_takeover_delay_and_resumes_fire() {
    let map = ArenaMap::flat(260, 40);
    let units = vec![
        crew_unit(
            1,
            0,
            "de-mg-crew-1914",
            Point { x: 20.5, y: 20.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "de-mg-crew-1914",
            Point { x: 19.6, y: 21.2 },
            Some(1),
            vec![],
        ),
        crew_unit(
            10,
            1,
            "fr-officer-1914",
            Point { x: 220.5, y: 18.5 },
            None,
            vec![],
        ),
        crew_unit(
            11,
            1,
            "fr-officer-1914",
            Point { x: 220.5, y: 20.5 },
            None,
            vec![],
        ),
        crew_unit(
            12,
            1,
            "fr-officer-1914",
            Point { x: 220.5, y: 22.5 },
            None,
            vec![],
        ),
    ];
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG Team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 20.5, y: 20.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map, 11, units, groups, mounts, None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    sc.factions[1].doctrine.engagement_distance = Some(10.0);

    let mut battle = Battle::new(sc).unwrap();
    // The crews and their enemies know each other from the opening: this tests fire, not
    // identification (`recognition.rs`).
    battle.identify_all_for_test();
    // A 6-round burst spans 0.65 s at 480 rpm after its 0.5 s lay (ADR 0029).
    for _ in 0..100 {
        battle.step();
        if battle.mounts_for_test()[0].shots_fired >= 6 {
            break;
        }
    }
    assert!(
        !battle.is_finished(),
        "battle should remain active for gunner takeover"
    );
    assert_eq!(battle.mounts_for_test()[0].gunner, Some(0));
    let shots_before = battle.mounts_for_test()[0].shots_fired;
    assert!(shots_before >= 6, "initial gunner should fire");

    // Incapacitate the original gunner (unit 1, index 0).
    let g = &mut battle.units_mut_for_test()[0];
    g.vitals.hp = 0.0;
    if let Some(w) = g.vitals.wounds.as_mut() {
        w.injury = InjuryState::Killed;
    }
    g.combat.behavior = Behavior::Dead;

    for _ in 0..100 {
        battle.step();
    }
    assert_eq!(
        battle.mounts_for_test()[0].gunner,
        Some(1),
        "loader (index 1) must replace fallen gunner"
    );
    assert!(
        battle.mounts_for_test()[0].shots_fired > shots_before,
        "replacement gunner should resume firing ({} vs {shots_before})",
        battle.mounts_for_test()[0].shots_fired
    );
}

#[test]
fn untrained_gunner_cannot_clear_jam_while_trained_crewman_clears_and_resumes_fire() {
    let run_jam_test = |proficiencies: Vec<WeaponProficiency>| {
        let map = ArenaMap::flat(180, 40);
        let units = vec![
            crew_unit(
                1,
                0,
                "de-infantry-1914",
                Point { x: 20.5, y: 20.5 },
                Some(1),
                proficiencies,
            ),
            crew_unit(
                10,
                1,
                "fr-infantry-1914",
                Point { x: 140.5, y: 20.5 },
                None,
                vec![],
            ),
        ];
        let groups = vec![GroupDefinition {
            id: 1,
            name: "Improvised Team".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }];
        let mounts = vec![EmplacedWeaponPlacement {
            id: 1,
            definition_id: "mg-08".into(),
            position: Point { x: 20.5, y: 20.5 },
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(0),
            ammo_rounds: 250,
            assigned_group: Some(1),
            ranged_in: None,
        }];
        let mut sc = mg_scenario(map, 17, units, groups, mounts, None);
        sc.factions[1].doctrine.mission = Some(Mission::Hold);
        sc.factions[1].doctrine.engagement_distance = Some(10.0);
        let mut battle = Battle::new(sc).unwrap();
        // The crews and their enemies know each other from the opening: this tests fire, not
        // identification (`recognition.rs`).
        battle.identify_all_for_test();
        battle.step();
        battle.mounts_mut_for_test()[0].jammed = true;
        for _ in 0..160 {
            // The lone target is kept unhurt, so the cleared gun's burst is not cut short by
            // its first hit.
            battle.bench_keep_unhurt(10, true);
            battle.step();
        }
        (
            battle.mounts_for_test()[0].jammed,
            battle.mounts_for_test()[0].shots_fired,
        )
    };

    let (untrained_jammed, untrained_shots) = run_jam_test(vec![]);
    let (trained_jammed, trained_shots) = run_jam_test(vec![WeaponProficiency::HeavyMg]);
    assert!(
        untrained_jammed && untrained_shots == 0,
        "untrained soldier must not clear MG jam"
    );
    assert!(
        !trained_jammed && trained_shots >= 6,
        "trained soldier should clear jam and fire ({trained_shots} shots)"
    );
}

#[test]
fn st_etienne_heats_and_overheats_faster_than_water_cooled_mg_08() {
    let run_sustained = |mount_id: &str, crew_def: &str| {
        let mut map = ArenaMap::flat(300, 40);
        // A tall wall beyond the beaten zone hides the rifleman from the crew, so he never fires
        // on it (no self-defence switch off the ordered zone) and is shielded from the sweep.
        map.obstacles.push(Obstacle {
            x: 250,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 3.0,
        });
        let units = vec![
            crew_unit(1, 0, crew_def, Point { x: 20.5, y: 20.5 }, Some(1), vec![]),
            crew_unit(2, 0, crew_def, Point { x: 19.6, y: 21.2 }, Some(1), vec![]),
            crew_unit(
                10,
                1,
                "fr-infantry-1914",
                Point { x: 260.5, y: 20.5 },
                None,
                vec![],
            ),
        ];
        let groups = vec![GroupDefinition {
            id: 1,
            name: "MG".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }];
        let mounts = vec![EmplacedWeaponPlacement {
            id: 1,
            definition_id: mount_id.into(),
            position: Point { x: 20.5, y: 20.5 },
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(0),
            ammo_rounds: 600,
            assigned_group: Some(1),
            ranged_in: None,
        }];
        let mut sc = mg_scenario(map, 29, units, groups, mounts, None);
        sc.factions[1].doctrine.mission = Some(Mission::Hold);
        sc.factions[1].doctrine.engagement_distance = Some(10.0);
        let mut battle = Battle::new(sc).unwrap();
        // Order beaten-zone fire so the gun fires continuously even if target drops.
        battle.mounts_mut_for_test()[0].beaten_zone_order =
            Some((Point { x: 240.5, y: 20.5 }, 4.0));
        let mut peak_heat = 0.0_f64;
        let mut overheated_ticks = 0u32;
        for _ in 0..800 {
            battle.step();
            let m = &battle.mounts_for_test()[0];
            peak_heat = peak_heat.max(m.heat);
            if battle.tick() < m.overheat_until_tick {
                overheated_ticks += 1;
            }
        }
        (
            peak_heat,
            overheated_ticks,
            battle.mounts_for_test()[0].shots_fired,
        )
    };

    let (mg08_heat, mg08_overheat, mg08_shots) = run_sustained("mg-08", "de-mg-crew-1914");
    let (st_heat, st_overheat, st_shots) = run_sustained("st-etienne-1907", "fr-mg-crew-1914");
    assert!(
        st_heat > mg08_heat + 25.0,
        "air-cooled St-Étienne should run much hotter than water-cooled MG 08 ({st_heat:.1} vs {mg08_heat:.1})"
    );
    assert!(
        mg08_overheat == 0 && st_overheat > 0,
        "St-Étienne should trigger forced overheat cooling pauses while MG 08 does not ({st_overheat} vs {mg08_overheat})"
    );
    assert!(
        mg08_shots > st_shots,
        "water-cooled 250-rd belt MG 08 should sustain higher round output than St-Étienne ({mg08_shots} vs {st_shots})"
    );
}

#[test]
fn orient_and_relocate_orders_pivot_pack_drag_and_setup_mount() {
    let mut map = ArenaMap::flat(140, 60);
    // Wall screens the passive enemy so the battle stays active throughout orient + relocate.
    map.obstacles.push(Obstacle {
        x: 100,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let units = vec![
        crew_unit(
            1,
            0,
            "de-officer-1914",
            Point { x: 18.5, y: 30.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "de-mg-crew-1914",
            Point { x: 22.5, y: 30.5 },
            Some(2),
            vec![],
        ),
        crew_unit(
            3,
            0,
            "de-mg-crew-1914",
            Point { x: 21.6, y: 31.2 },
            Some(2),
            vec![],
        ),
        crew_unit(
            20,
            1,
            "fr-officer-1914",
            Point { x: 130.5, y: 30.5 },
            None,
            vec![],
        ),
    ];
    let groups = vec![
        GroupDefinition {
            id: 1,
            name: "Zug".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
        GroupDefinition {
            id: 2,
            name: "MG".into(),
            faction: 0,
            parent: Some(1),
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        },
    ];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 7,
        definition_id: "mg-08".into(),
        position: Point { x: 22.5, y: 30.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(2),
        ranged_in: None,
    }];
    let mut sc = mg_scenario(
        map,
        19,
        units,
        groups,
        mounts,
        Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: true,
        }),
    );
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    sc.factions[1].doctrine.engagement_distance = Some(5.0);

    let mut battle = Battle::new(sc).unwrap();
    battle.step();
    // 1. OrientEmplaced south (+pi/2).
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 2 },
            payload: OrderPayload::OrientEmplaced {
                mount_id: 7,
                target_point: Point { x: 22.5, y: 55.5 },
            },
            plan: None,
        })
        .expect("orient order queues");
    for _ in 0..140 {
        battle.step();
    }
    assert!(
        crew::angle_diff(
            battle.mounts_for_test()[0].facing_rad,
            std::f64::consts::FRAC_PI_2
        ) < 0.15,
        "mount should pivot south, got {:.2}",
        battle.mounts_for_test()[0].facing_rad
    );

    // 2. RelocateEmplaced east to (34.5, 30.5) facing east (0.0).
    let dest = Point { x: 34.5, y: 30.5 };
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 2 },
            payload: OrderPayload::RelocateEmplaced {
                mount_id: 7,
                destination: dest,
                facing_rad: 0.0,
            },
            plan: None,
        })
        .expect("relocate order queues");
    let mut saw_packed = false;
    // Packing takes 25 s and setting up 30 s for the MG 08 sled (ADR 0029).
    for _ in 0..1600 {
        battle.step();
        if battle.mounts_for_test()[0].state.kind() == MountStateKind::Packed {
            saw_packed = true;
        }
    }
    assert!(saw_packed, "relocation must pack and drag the mount");
    let m = &battle.mounts_for_test()[0];
    assert_eq!(m.state.kind(), MountStateKind::Emplaced);
    assert!(
        m.position.distance(dest) <= 1.5,
        "mount should relocate to destination, got {:?}",
        m.position
    );
    assert!(crew::angle_diff(m.facing_rad, 0.0) < 0.15);
}

#[test]
fn overrunning_unguarded_mg_captures_turns_and_fires_on_former_owners() {
    let map = ArenaMap::flat(180, 40);
    // Former owners (faction 0, pistol-armed officers outside 50 m pistol range) far east;
    // captor (faction 1, MG-trained) right beside unguarded MG facing west.
    let units = vec![
        crew_unit(
            1,
            0,
            "de-officer-1914",
            Point { x: 140.5, y: 19.5 },
            None,
            vec![],
        ),
        crew_unit(
            3,
            0,
            "de-officer-1914",
            Point { x: 140.5, y: 21.5 },
            None,
            vec![],
        ),
        // A third officer, so rounds that put men down (ADR 0031 §1) leave the gun a target.
        crew_unit(
            4,
            0,
            "de-officer-1914",
            Point { x: 140.5, y: 23.5 },
            None,
            vec![],
        ),
        crew_unit(
            2,
            1,
            "fr-mg-crew-1914",
            Point { x: 21.0, y: 20.5 },
            None,
            vec![],
        ),
    ];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 20.5, y: 20.5 },
        facing_rad: std::f64::consts::PI, // initially facing west, away from faction 0
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: None,
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map, 23, units, vec![], mounts, None);
    sc.factions[0].doctrine.engagement_distance = Some(5.0);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut battle = Battle::new(sc).unwrap();
    // The crews and their enemies know each other from the opening: this tests fire, not
    // identification (`recognition.rs`).
    battle.identify_all_for_test();
    for _ in 0..180 {
        battle.step();
    }
    let m = &battle.mounts_for_test()[0];
    assert_eq!(
        m.faction,
        Some(1),
        "hostile soldier should capture unguarded MG"
    );
    assert!(
        crew::angle_diff(m.facing_rad, 0.0) < 0.3,
        "captured MG should pivot toward former owners, got {:.2}",
        m.facing_rad
    );
    assert!(
        m.shots_fired >= 6,
        "captured MG should fire remaining ammo at former owners ({} shots)",
        m.shots_fired
    );
}

#[test]
fn fog_of_war_hides_unspotted_enemy_mount_and_masks_hostile_internals() {
    let mut map = ArenaMap::flat(140, 40);
    // Tall wall blocks all LOS between faction 0 and faction 1's MG.
    map.obstacles.push(Obstacle {
        x: 70,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    let units = vec![
        crew_unit(
            1,
            0,
            "fr-infantry-1914",
            Point { x: 20.5, y: 20.5 },
            None,
            vec![],
        ),
        crew_unit(
            2,
            1,
            "de-mg-crew-1914",
            Point { x: 100.5, y: 20.5 },
            None,
            vec![],
        ),
    ];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 100.5, y: 20.5 },
        facing_rad: std::f64::consts::PI,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(1),
        ammo_rounds: 250,
        assigned_group: None,
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map.clone(), 31, units.clone(), vec![], mounts.clone(), None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut hidden_battle = Battle::new(sc).unwrap();
    hidden_battle.step();
    let f0_hidden = hidden_battle.mounts_for_viewer(&Viewer::Faction { faction_id: 0 });
    assert!(
        f0_hidden.is_empty(),
        "unspotted enemy mount behind wall must not leak to hostile viewer"
    );
    let f1_own = hidden_battle.mounts_for_viewer(&Viewer::Faction { faction_id: 1 });
    assert_eq!(f1_own.len(), 1);
    assert_eq!(f1_own[0].loaded_rounds, Some(250));

    // Remove wall: having fired, it is now visible, but hostile internals (ammo/heat) must stay masked (`None`).
    let open = ArenaMap::flat(140, 40);
    let mut sc_open = mg_scenario(open, 31, units, vec![], mounts, None);
    sc_open.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut open_battle = Battle::new(sc_open).unwrap();
    open_battle.mounts_mut_for_test()[0].shots_fired = 1;
    open_battle.step();
    let f0_seen = open_battle.mounts_for_viewer(&Viewer::Faction { faction_id: 0 });
    assert_eq!(
        f0_seen.len(),
        1,
        "directly visible enemy mount should appear"
    );
    assert_eq!(f0_seen[0].loaded_rounds, None);
    assert_eq!(f0_seen[0].reserve_rounds, None);
    assert_eq!(f0_seen[0].heat, None);
}
