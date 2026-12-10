//! Native integration tests for recursive unit groups, doctrine inheritance,
//! provenance, validation codes, and acting-leader resolution (ADR 0010).

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn unit(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: pt(x, y),
        doctrine: DoctrineOverrides::default(),
        group,
        loadout: None,
        ..Default::default()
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
        standing_plan: None,
    }
}

fn base_scenario() -> Scenario {
    Scenario {
        map: ArenaMap::flat(32, 20),
        seed: 7,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![unit(1, 0, 4.5, 10.5, None), unit(2, 1, 24.5, 10.5, None)],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    }
}

fn has_issue(issues: &[AnalysisIssue], code: IssueCode, severity: IssueSeverity) -> bool {
    issues
        .iter()
        .any(|i| i.code == code && i.severity == severity)
}

#[test]
fn structural_validation_rejects_cycles_before_terrain_queries() {
    // Self-cycle
    let mut self_cycle = base_scenario();
    self_cycle.groups = vec![group(1, "Loop", 0, Some(1), None)];
    let analysis = analyze_scenario(&self_cycle);
    assert!(!analysis.structural_valid);
    assert!(!analysis.can_start);
    assert!(
        analysis.cells.is_empty(),
        "structural rejection must stop before terrain analysis"
    );
    assert!(has_issue(
        &analysis.issues,
        IssueCode::GroupCycle,
        IssueSeverity::Error
    ));
    assert!(Battle::new(self_cycle).is_err());

    // 3-node cycle: 1 -> 2 -> 3 -> 1
    let mut three_cycle = base_scenario();
    three_cycle.groups = vec![
        group(1, "A", 0, Some(2), None),
        group(2, "B", 0, Some(3), None),
        group(3, "C", 0, Some(1), None),
    ];
    let analysis = analyze_scenario(&three_cycle);
    assert!(!analysis.structural_valid);
    assert!(analysis.cells.is_empty());
    assert!(has_issue(
        &analysis.issues,
        IssueCode::GroupCycle,
        IssueSeverity::Error
    ));
}

#[test]
fn structural_validation_enforces_depth_and_element_limits() {
    // Depth 8 is allowed (at the engine limit).
    let mut ok_depth = base_scenario();
    for level in 1..=(ENGINE_MAX_GROUP_DEPTH as u32) {
        ok_depth.groups.push(group(
            level,
            &format!("Level {level}"),
            0,
            if level == 1 { None } else { Some(level - 1) },
            None,
        ));
    }
    ok_depth.units[0].group = Some(ENGINE_MAX_GROUP_DEPTH as u32);
    let analysis = analyze_scenario(&ok_depth);
    assert!(analysis.structural_valid);
    assert!(analysis.can_start);
    assert!(!analysis.cells.is_empty());

    // Depth 9 exceeds ENGINE_MAX_GROUP_DEPTH and is rejected structurally before terrain queries.
    let mut over_depth = ok_depth;
    let extra = (ENGINE_MAX_GROUP_DEPTH as u32) + 1;
    over_depth
        .groups
        .push(group(extra, "Too Deep", 0, Some(extra - 1), None));
    let analysis = analyze_scenario(&over_depth);
    assert!(!analysis.structural_valid);
    assert!(analysis.cells.is_empty());
    assert!(has_issue(
        &analysis.issues,
        IssueCode::GroupDepthExceeded,
        IssueSeverity::Error
    ));

    // Exceeding ENGINE_MAX_GROUPS is rejected structurally.
    let mut too_many = base_scenario();
    too_many.groups = (1..=(ENGINE_MAX_GROUPS as u32 + 1))
        .map(|id| group(id, &format!("G{id}"), 0, None, None))
        .collect();
    let analysis = analyze_scenario(&too_many);
    assert!(!analysis.structural_valid);
    assert!(analysis.cells.is_empty());
    assert!(has_issue(
        &analysis.issues,
        IssueCode::ExcessiveScenarioElements,
        IssueSeverity::Error
    ));
}

#[test]
fn structural_validation_rejects_non_finite_overrides() {
    let mut s_faction = base_scenario();
    s_faction.factions[0].doctrine.engagement_distance = Some(f64::NAN);
    let a = analyze_scenario(&s_faction);
    assert!(!a.structural_valid);
    assert!(has_issue(
        &a.issues,
        IssueCode::NonFiniteValue,
        IssueSeverity::Error
    ));

    let mut s_group = base_scenario();
    let mut g = group(1, "Alpha", 0, None, Some(1));
    g.doctrine.fallback_hp = Some(f64::INFINITY);
    s_group.groups = vec![g];
    s_group.units[0].group = Some(1);
    let a = analyze_scenario(&s_group);
    assert!(!a.structural_valid);
    assert!(has_issue(
        &a.issues,
        IssueCode::NonFiniteValue,
        IssueSeverity::Error
    ));
}

#[test]
fn structural_validation_rejects_duplicate_group_faction_and_unit_ids() {
    // Duplicate group ID is structurally rejected before terrain analysis (M2).
    let mut s = base_scenario();
    s.groups = vec![
        group(1, "First", 0, None, Some(1)),
        group(1, "Duplicate", 0, None, None),
    ];
    s.units[0].group = Some(1);
    let a = analyze_scenario(&s);
    assert!(!a.structural_valid);
    assert!(!a.can_start);
    assert!(a.cells.is_empty());
    assert!(has_issue(
        &a.issues,
        IssueCode::DuplicateGroupId,
        IssueSeverity::Error
    ));

    // Duplicate unit ID is structurally rejected.
    let mut dup_unit = base_scenario();
    dup_unit.units[1].id = dup_unit.units[0].id;
    let a = analyze_scenario(&dup_unit);
    assert!(!a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::DuplicateUnitId,
        IssueSeverity::Error
    ));

    // Duplicate faction ID is structurally rejected.
    let mut dup_faction = base_scenario();
    dup_faction.factions[1].id = dup_faction.factions[0].id;
    let a = analyze_scenario(&dup_faction);
    assert!(!a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::DuplicateFactionId,
        IssueSeverity::Error
    ));
}

#[test]
fn validation_flags_all_recoverable_group_and_override_errors() {
    // Invalid group name (empty and too long)
    let mut s = base_scenario();
    s.groups = vec![
        group(1, "   ", 0, None, Some(1)),
        group(2, &"X".repeat(65), 0, None, None),
    ];
    s.units[0].group = Some(1);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    let name_errors = a
        .issues
        .iter()
        .filter(|i| i.code == IssueCode::InvalidGroupName && i.severity == IssueSeverity::Error)
        .count();
    assert_eq!(name_errors, 2);

    // Unknown group faction
    let mut s = base_scenario();
    s.groups = vec![group(1, "Ghost", 99, None, None)];
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::UnknownGroupFaction,
        IssueSeverity::Error
    ));

    // Unknown parent group
    let mut s = base_scenario();
    s.groups = vec![group(1, "Orphan", 0, Some(999), Some(1))];
    s.units[0].group = Some(1);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::UnknownGroupParent,
        IssueSeverity::Error
    ));

    // Parent group from a different faction
    let mut s = base_scenario();
    s.groups = vec![
        group(1, "South HQ", 1, None, Some(2)),
        group(2, "North Section", 0, Some(1), Some(1)),
    ];
    s.units[0].group = Some(2);
    s.units[1].group = Some(1);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::GroupParentFactionMismatch,
        IssueSeverity::Error
    ));

    // Invalid designated leader: unknown unit, ungrouped unit, or child-subgroup member (must be direct member)
    let mut s = base_scenario();
    s.groups = vec![
        group(1, "Platoon", 0, None, Some(1)), // unit 1 is in subgroup 2, NOT direct member of 1!
        group(2, "Section", 0, Some(1), Some(999)), // unit 999 does not exist
    ];
    s.units[0].group = Some(2);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    let leader_errors = a
        .issues
        .iter()
        .filter(|i| i.code == IssueCode::InvalidGroupLeader && i.severity == IssueSeverity::Error)
        .count();
    assert_eq!(leader_errors, 2);

    // Unknown unit group & unit group faction mismatch
    let mut s = base_scenario();
    s.groups = vec![group(10, "South Section", 1, None, Some(2))];
    s.units[0].group = Some(10); // faction 0 assigned to faction 1 group
    s.units[1].group = Some(10);
    s.units.push(unit(3, 0, 5.5, 10.5, Some(77))); // unknown group 77
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::UnitGroupFactionMismatch,
        IssueSeverity::Error
    ));
    assert!(has_issue(
        &a.issues,
        IssueCode::UnknownUnitGroup,
        IssueSeverity::Error
    ));

    // Invalid doctrine & inventory doctrine overrides on faction and group remain editable drafts
    let mut s = base_scenario();
    s.factions[0].doctrine.engagement_distance = Some(0.5);
    let mut g = group(1, "Alpha", 0, None, Some(1));
    g.doctrine.grenades = Some(GrenadeDoctrine {
        policy: GrenadePolicy::AnySafeTarget,
        max_distance: 99.0,
        min_enemies: 2,
        safety_margin: 1.0,
    });
    s.groups = vec![g];
    s.units[0].group = Some(1);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(!a.can_start);
    assert!(has_issue(
        &a.issues,
        IssueCode::InvalidDoctrine,
        IssueSeverity::Error
    ));
    assert!(has_issue(
        &a.issues,
        IssueCode::InvalidInventoryDoctrine,
        IssueSeverity::Error
    ));
}

#[test]
fn empty_groups_and_leaderless_groups_produce_warnings_but_can_start() {
    let mut s = base_scenario();
    s.groups = vec![
        group(1, "Platoon", 0, None, None), // has child group 2, no leader -> GroupWithoutLeader only
        group(2, "Empty Section", 0, Some(1), None), // no soldiers or children, no leader -> EmptyGroup + GroupWithoutLeader
        group(3, "Populated Section", 0, Some(1), Some(1)), // has soldier 1 + leader 1 -> no warnings
    ];
    s.units[0].group = Some(3);
    let a = analyze_scenario(&s);
    assert!(a.structural_valid);
    assert!(a.can_start);

    let empty_warnings: Vec<_> = a
        .issues
        .iter()
        .filter(|i| i.code == IssueCode::EmptyGroup && i.severity == IssueSeverity::Warning)
        .collect();
    assert_eq!(empty_warnings.len(), 1);
    assert!(empty_warnings[0].message.contains("Empty Section"));

    let leader_warnings: Vec<_> = a
        .issues
        .iter()
        .filter(|i| i.code == IssueCode::GroupWithoutLeader && i.severity == IssueSeverity::Warning)
        .collect();
    assert_eq!(leader_warnings.len(), 2);
}

#[test]
fn doctrine_inheritance_resolves_every_level_and_tracks_provenance() {
    let mut s = base_scenario();

    // Faction 0 overrides fallback_hp, route_preference, and medical.
    let faction_med = MedicalDoctrine {
        policy: MedicalPolicy::Never,
        hp_threshold: 55.0,
        safe_seconds: 3.0,
        cooldown_seconds: 8.0,
    };
    s.factions[0].doctrine = DoctrineOverrides {
        fallback_hp: Some(45.0),
        route_preference: Some(RoutePreference::Protected),
        medical: Some(faction_med.clone()),
        ..DoctrineOverrides::default()
    };

    // Root group (Platoon) overrides engagement_distance, position_preference, and grenades.
    let platoon_grenades = GrenadeDoctrine {
        policy: GrenadePolicy::Never,
        max_distance: 6.0,
        min_enemies: 2,
        safety_margin: 2.0,
    };
    let mut platoon = group(10, "1st Platoon", 0, None, None);
    platoon.doctrine = DoctrineOverrides {
        engagement_distance: Some(11.0),
        position_preference: Some(PositionPreference::Cover),
        grenades: Some(platoon_grenades),
        ..DoctrineOverrides::default()
    };

    // Child group (Section) overrides grenades (whole sub-struct) and out_of_ammo_behavior.
    let section_grenades = GrenadeDoctrine {
        policy: GrenadePolicy::AnySafeTarget,
        max_distance: 5.5,
        min_enemies: 3,
        safety_margin: 1.5,
    };
    let mut section = group(20, "Alpha Section", 0, Some(10), Some(1));
    section.doctrine = DoctrineOverrides {
        grenades: Some(section_grenades.clone()),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        ..DoctrineOverrides::default()
    };

    s.groups = vec![platoon, section];

    // Unit 1 (in Alpha Section) overrides only fire_while_moving; leaves engagement_distance,
    // fallback_hp, position_preference, route_preference, grenades, medical, out_of_ammo inherited.
    s.units[0].group = Some(20);
    s.units[0].doctrine = DoctrineOverrides {
        fire_while_moving: Some(true),
        ..DoctrineOverrides::default()
    };

    // Unit 3 (ungrouped in Faction 0) overrides engagement_distance only.
    let mut u3 = unit(3, 0, 5.5, 12.5, None);
    u3.doctrine = DoctrineOverrides {
        engagement_distance: Some(4.0),
        ..DoctrineOverrides::default()
    };
    s.units.push(u3);

    let analysis = analyze_scenario(&s);
    assert!(analysis.can_start);

    // Check section group resolved doctrine & provenance.
    let sec_resolved = analysis
        .group_doctrines
        .iter()
        .find(|g| g.group_id == 20)
        .expect("section doctrine resolved");
    assert_eq!(sec_resolved.effective.engagement_distance, 11.0);
    assert_eq!(
        sec_resolved.provenance.engagement_distance,
        DoctrineSource::Group {
            group_id: 10,
            name: "1st Platoon".into(),
        }
    );
    assert_eq!(sec_resolved.effective.fallback_hp, 45.0);
    assert_eq!(
        sec_resolved.provenance.fallback_hp,
        DoctrineSource::Faction {
            faction_id: 0,
            name: "North".into(),
        }
    );
    assert_eq!(sec_resolved.effective.grenades, section_grenades);
    assert_eq!(
        sec_resolved.provenance.grenades,
        DoctrineSource::Group {
            group_id: 20,
            name: "Alpha Section".into(),
        }
    );
    assert!(!sec_resolved.effective.fire_while_moving);
    assert_eq!(
        sec_resolved.provenance.fire_while_moving,
        DoctrineSource::GameDefault
    );

    // Check Unit 1 (grouped) effective doctrine & provenance across all 5 levels.
    let u1_resolved = analysis
        .unit_doctrines
        .iter()
        .find(|u| u.unit_id == 1)
        .expect("unit 1 doctrine resolved");
    assert_eq!(u1_resolved.effective.engagement_distance, 11.0);
    assert_eq!(
        u1_resolved.provenance.engagement_distance,
        DoctrineSource::Group {
            group_id: 10,
            name: "1st Platoon".into(),
        }
    );
    assert_eq!(u1_resolved.effective.fallback_hp, 45.0);
    assert_eq!(
        u1_resolved.provenance.fallback_hp,
        DoctrineSource::Faction {
            faction_id: 0,
            name: "North".into(),
        }
    );
    assert_eq!(
        u1_resolved.effective.position_preference,
        PositionPreference::Cover
    );
    assert_eq!(
        u1_resolved.provenance.position_preference,
        DoctrineSource::Group {
            group_id: 10,
            name: "1st Platoon".into(),
        }
    );
    assert_eq!(
        u1_resolved.effective.route_preference,
        RoutePreference::Protected
    );
    assert_eq!(
        u1_resolved.provenance.route_preference,
        DoctrineSource::Faction {
            faction_id: 0,
            name: "North".into(),
        }
    );
    assert_eq!(u1_resolved.effective.grenades, section_grenades);
    assert_eq!(
        u1_resolved.provenance.grenades,
        DoctrineSource::Group {
            group_id: 20,
            name: "Alpha Section".into(),
        }
    );
    assert_eq!(u1_resolved.effective.medical, faction_med);
    assert_eq!(
        u1_resolved.provenance.medical,
        DoctrineSource::Faction {
            faction_id: 0,
            name: "North".into(),
        }
    );
    assert_eq!(
        u1_resolved.effective.out_of_ammo_behavior,
        OutOfAmmoBehavior::ContinueDoctrine
    );
    assert_eq!(
        u1_resolved.provenance.out_of_ammo_behavior,
        DoctrineSource::Group {
            group_id: 20,
            name: "Alpha Section".into(),
        }
    );
    assert!(u1_resolved.effective.fire_while_moving);
    assert_eq!(
        u1_resolved.provenance.fire_while_moving,
        DoctrineSource::Unit { unit_id: 1 }
    );

    // Check Unit 3 (ungrouped) resolves GameDefault -> Faction -> Unit.
    let u3_resolved = analysis
        .unit_doctrines
        .iter()
        .find(|u| u.unit_id == 3)
        .expect("unit 3 doctrine resolved");
    assert_eq!(u3_resolved.effective.engagement_distance, 4.0);
    assert_eq!(
        u3_resolved.provenance.engagement_distance,
        DoctrineSource::Unit { unit_id: 3 }
    );
    assert_eq!(u3_resolved.effective.fallback_hp, 45.0);
    assert_eq!(
        u3_resolved.provenance.fallback_hp,
        DoctrineSource::Faction {
            faction_id: 0,
            name: "North".into(),
        }
    );
    assert_eq!(
        u3_resolved.effective.position_preference,
        catalog().default_doctrine.position_preference
    );
    assert_eq!(
        u3_resolved.provenance.position_preference,
        DoctrineSource::GameDefault
    );
}

#[test]
fn inherited_group_doctrine_drives_battle_behavior_and_unit_override_wins() {
    let make = |unit_override: Option<f64>| {
        let mut s = Scenario {
            map: ArenaMap::flat(24, 8),
            seed: 11,
            factions: default_factions(),
            groups: vec![GroupDefinition {
                id: 1,
                name: "Close Assault Platoon".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides {
                    engagement_distance: Some(3.0),
                    fallback_hp: Some(0.0),
                    grenades: Some(GrenadeDoctrine {
                        policy: GrenadePolicy::Never,
                        ..Default::default()
                    }),
                    medical: Some(MedicalDoctrine {
                        policy: MedicalPolicy::Never,
                        ..Default::default()
                    }),
                    ..DoctrineOverrides::default()
                },
                standing_plan: None,
            }],
            loadouts: vec![],
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: pt(2.5, 4.5),
                    doctrine: DoctrineOverrides {
                        engagement_distance: unit_override,
                        ..DoctrineOverrides::default()
                    },
                    group: Some(1),
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: pt(14.5, 4.5),
                    doctrine: DoctrineOverrides {
                        engagement_distance: Some(8.0),
                        fallback_hp: Some(0.0),
                        mission: Some(Mission::Hold),
                        grenades: Some(GrenadeDoctrine {
                            policy: GrenadePolicy::Never,
                            ..Default::default()
                        }),
                        medical: Some(MedicalDoctrine {
                            policy: MedicalPolicy::Never,
                            ..Default::default()
                        }),
                        ..DoctrineOverrides::default()
                    },
                    group: None,
                    // Unarmed holding target isolates unit 1's inherited vs overridden engagement distance.
                    loadout: Some(UnitLoadout::Inline { entries: vec![] }),
                    ..Default::default()
                },
            ],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(60.0),
        };
        // Also ensure weapon range warning reads effective engagement distance.
        s.factions[1].doctrine = DoctrineOverrides::default();
        s
    };

    let first_shot_x = |s: Scenario| {
        let mut b = Battle::new(s).unwrap();
        for _ in 0..400 {
            b.step();
            let snap = b.snapshot();
            if snap.units[0].shots_fired > 0 {
                return snap.units[0].position.x;
            }
        }
        panic!("unit 1 never fired");
    };

    let inherited_x = first_shot_x(make(None));
    let overridden_x = first_shot_x(make(Some(12.0)));
    assert!(
        inherited_x > overridden_x + 3.0,
        "unit inheriting 3 m group doctrine should advance much closer before firing ({inherited_x:.2}) than unit overriding to 12 m ({overridden_x:.2})"
    );
}

#[test]
fn acting_leader_returns_designated_leader_then_falls_back_to_lowest_living_direct_member() {
    let mut s = Scenario {
        map: ArenaMap::flat(24, 14),
        seed: 5,
        factions: default_factions(),
        groups: vec![
            // Parent platoon has no direct members (only child section 2) -> acting_leader(1) == None!
            group(1, "1st Platoon", 0, None, None),
            // Child section has direct members 3, 5, 7 with designated leader 5 (not the lowest ID).
            group(2, "Alpha Section", 0, Some(1), Some(5)),
        ],
        loadouts: vec![],
        units: vec![
            // Unit 5 (designated leader): stands in the open facing enemy fire so it is eliminated.
            UnitPlacement {
                id: 5,
                faction: 0,
                definition_id: "infantry".into(),
                position: pt(8.5, 7.5),
                doctrine: DoctrineOverrides {
                    engagement_distance: Some(12.0),
                    fallback_hp: Some(0.0),
                    grenades: Some(GrenadeDoctrine {
                        policy: GrenadePolicy::Never,
                        ..Default::default()
                    }),
                    medical: Some(MedicalDoctrine {
                        policy: MedicalPolicy::Never,
                        ..Default::default()
                    }),
                    ..DoctrineOverrides::default()
                },
                group: Some(2),
                loadout: None,
                ..Default::default()
            },
            // Units 7 and 3 (direct members of section 2): tucked safely behind a full-height wall.
            UnitPlacement {
                id: 7,
                faction: 0,
                definition_id: "infantry".into(),
                position: pt(2.5, 2.5),
                doctrine: DoctrineOverrides {
                    fallback_hp: Some(100.0),
                    ..DoctrineOverrides::default()
                },
                group: Some(2),
                loadout: None,
                ..Default::default()
            },
            UnitPlacement {
                id: 3,
                faction: 0,
                definition_id: "infantry".into(),
                position: pt(2.5, 3.5),
                doctrine: DoctrineOverrides {
                    fallback_hp: Some(100.0),
                    ..DoctrineOverrides::default()
                },
                group: Some(2),
                loadout: None,
                ..Default::default()
            },
            // Three faction-1 riflemen concentrate fire on unit 5 at close range.
            unit(10, 1, 13.5, 6.5, None),
            unit(11, 1, 13.5, 7.5, None),
            unit(12, 1, 13.5, 8.5, None),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(120.0),
    };
    // Full-height wall isolating units 3 and 7 from the southern firing line.
    for y in 0..6 {
        s.map.obstacles.push(Obstacle {
            x: 5,
            y,
            width: 1,
            height: 1,
            height_metres: 3.0,
        });
    }
    for x in 0..5 {
        s.map.obstacles.push(Obstacle {
            x,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 3.0,
        });
    }
    for u in &mut s.units[3..] {
        u.doctrine.fallback_hp = Some(0.0);
        u.doctrine.engagement_distance = Some(10.0);
    }

    let mut b = Battle::new(s).unwrap();
    // Initially:
    // - Unknown group -> None
    assert_eq!(b.acting_leader(999), None);
    // - Parent group 1 has living subgroup members, but NO direct members -> None
    assert_eq!(b.acting_leader(1), None);
    // - Section 2 has designated leader 5 alive -> returns 5 (not lower ID 3)
    assert_eq!(b.acting_leader(2), Some(5));

    // Advance until unit 5 is eliminated.
    let mut leader_died = false;
    for _ in 0..1200 {
        b.step();
        let snap = b.snapshot();
        if snap
            .units
            .iter()
            .any(|u| u.id == 5 && (u.hp.unwrap() <= 0.0 || u.behavior == Behavior::Incapacitated))
        {
            leader_died = true;
            break;
        }
    }
    assert!(leader_died, "expected designated leader 5 to be eliminated");

    // Once designated leader 5 is dead, acting_leader(2) falls back to lowest living direct member: 3.
    assert_eq!(b.acting_leader(2), Some(3));
    assert_eq!(b.acting_leader(1), None);
}

#[test]
fn acting_leader_returns_none_when_all_direct_members_are_dead() {
    let mut s = Scenario {
        map: ArenaMap::flat(20, 10),
        seed: 2,
        factions: default_factions(),
        groups: vec![group(1, "Solo", 0, None, Some(1))],
        loadouts: vec![],
        units: vec![
            unit(1, 0, 6.5, 5.5, Some(1)),
            unit(2, 1, 10.5, 4.5, None),
            unit(3, 1, 10.5, 5.5, None),
            unit(4, 1, 10.5, 6.5, None),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(120.0),
    };
    for u in &mut s.units {
        u.doctrine.fallback_hp = Some(0.0);
        u.doctrine.engagement_distance = Some(10.0);
    }
    let mut b = Battle::new(s).unwrap();
    assert_eq!(b.acting_leader(1), Some(1));

    let mut died = false;
    for _ in 0..1200 {
        b.step();
        let u0 = &b.snapshot().units[0];
        if u0.hp.unwrap() <= 0.0 || u0.behavior == Behavior::Incapacitated {
            died = true;
            break;
        }
    }
    assert!(died, "expected sole group member to be eliminated");
    assert_eq!(b.acting_leader(1), None);
}
