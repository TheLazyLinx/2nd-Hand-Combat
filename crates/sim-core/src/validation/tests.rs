use super::*;

pub(super) fn scenario() -> Scenario {
    Scenario {
        map: crate::catalog().maps[0].map.clone(),
        seed: 1,
        factions: vec![
            FactionDefinition {
                id: 1,
                name: "North".into(),
                color: 0x315f62,
                patrol_direction: PatrolDirection::Forward,
                doctrine: DoctrineOverrides::default(),
            },
            FactionDefinition {
                id: 2,
                name: "South".into(),
                color: 0xa24f32,
                patrol_direction: PatrolDirection::Reverse,
                doctrine: DoctrineOverrides::default(),
            },
        ],
        groups: vec![],
        units: vec![],
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    }
}

#[test]
fn structural_gate_rejects_nonfinite_values_and_excessive_inputs() {
    let mut s = scenario();
    s.time_limit = Some(f64::NAN);
    assert!(!analyze_scenario(&s).structural_valid);
    assert!(!validate_scenario(&s, true).valid);
    s.time_limit = None;
    assert!(analyze_scenario(&s).structural_valid);
    assert!(validate_scenario(&s, false).valid);
    s.time_limit = Some(180.0);
    s.map = ArenaMap::flat(2, 2);
    s.map.patrol = vec![Point { x: 0.5, y: 0.5 }; 5];
    assert!(!analyze_scenario(&s).structural_valid);
    s.map.patrol.clear();
    s.map.obstacles = vec![
        Obstacle {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
            height_metres: 1.0
        };
        4
    ];
    assert!(analyze_scenario(&s).structural_valid);
    s.map.obstacles.push(s.map.obstacles[0].clone());
    assert!(!analyze_scenario(&s).structural_valid);
    s.map.obstacles.clear();
    let unit = UnitPlacement {
        id: 1,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 0.5, y: 0.5 },
        doctrine: crate::catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    };
    s.units = vec![unit; ENGINE_MAX_UNITS + 1];
    assert!(!analyze_scenario(&s).structural_valid);
    s.units.truncate(1);
    s.units[0].doctrine.fallback_hp = Some(f64::INFINITY);
    assert!(!analyze_scenario(&s).structural_valid);
}

#[test]
fn rejects_malformed_terrain_arrays_without_accessing_them() {
    let mut s = scenario();
    s.map.elevations.clear();
    s.map.surfaces.clear();
    assert!(!validate_scenario(&s, false).valid);
}

#[test]
fn rejects_overlapping_and_out_of_bounds_obstacles() {
    let mut s = scenario();
    s.map.obstacles.push(s.map.obstacles[0].clone());
    assert!(!validate_scenario(&s, false).valid);
    s.map.obstacles.clear();
    s.map.obstacles.push(Obstacle {
        x: u32::MAX,
        y: 0,
        width: 2,
        height: 1,
        height_metres: 1.0,
    });
    assert!(!validate_scenario(&s, false).valid);
}

#[test]
fn inventory_doctrine_rejects_invalid_steps_and_unsafe_ranges() {
    let mut s = scenario();
    s.units.push(UnitPlacement {
        id: 1,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 2.5, y: 2.5 },
        doctrine: crate::catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 2.1;
    let invalid = validate_scenario(&s, false);
    assert!(!invalid.valid);
    assert_eq!(invalid.issues[0].code, IssueCode::InvalidInventoryDoctrine);
    assert_eq!(invalid.issues[0].unit_id, Some(1));
    assert!(invalid.issues[0].message.contains("Inventory doctrine"));

    // Out-of-range grenade settings remain structurally safe/editable in Map Maker,
    // while still blocking battle start with a located error issue.
    s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 2.0;
    s.units[0].doctrine.grenades.as_mut().unwrap().safety_margin = 0.5;
    let unsafe_range = analyze_scenario(&s);
    assert!(unsafe_range.structural_valid);
    assert!(!unsafe_range.can_start);
    assert!(!unsafe_range.cells.is_empty());
    assert!(unsafe_range.issues.iter().any(|i| {
        i.severity == IssueSeverity::Error
            && i.code == IssueCode::InvalidInventoryDoctrine
            && i.unit_id == Some(1)
            && i.position == Some(Point { x: 2.5, y: 2.5 })
    }));

    // Non-finite inventory doctrine values are still rejected at the structural gate.
    s.units[0].doctrine.medical.as_mut().unwrap().hp_threshold = f64::NAN;
    let non_finite = analyze_scenario(&s);
    assert!(!non_finite.structural_valid);
    assert_eq!(non_finite.issues[0].code, IssueCode::NonFiniteValue);

    s.units[0].doctrine.medical.as_mut().unwrap().hp_threshold = 50.0;
    s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 3.0;
    let fixed = analyze_scenario(&s);
    assert!(fixed.structural_valid);
    assert!(validate_scenario(&s, false).valid);
}

#[test]
fn validation_accepts_three_factions_and_rejects_single_or_duplicate_factions() {
    let mut s = scenario();
    s.factions.push(FactionDefinition {
        id: 3,
        name: "East".into(),
        color: 0x5d6e37,
        patrol_direction: PatrolDirection::Forward,
        doctrine: DoctrineOverrides::default(),
    });
    assert!(validate_scenario(&s, false).valid);
    s.factions.truncate(1);
    assert!(!validate_scenario(&s, false).valid);
    s.factions.push(s.factions[0].clone());
    assert!(!validate_scenario(&s, false).valid);
}

/// The browser importer checks only that these fields are text and numbers (review SMELL-2), so
/// Rust is the one place that rejects their values.
#[test]
fn validation_rejects_faction_names_and_colours_out_of_range() {
    let codes = |s: &Scenario| -> Vec<IssueCode> {
        validate_scenario(s, false)
            .issues
            .into_iter()
            .map(|i| i.code)
            .collect()
    };
    let mut s = scenario();
    s.factions[0].name = "x".repeat(64);
    s.factions[1].color = 0x00FF_FFFF;
    assert!(
        validate_scenario(&s, false).valid,
        "the limits are inclusive"
    );

    s.factions[0].name = "x".repeat(65);
    assert_eq!(codes(&s), vec![IssueCode::InvalidFactionName]);
    s.factions[0].name = "   ".into();
    assert_eq!(codes(&s), vec![IssueCode::InvalidFactionName]);

    s.factions[0].name = "North".into();
    s.factions[1].color = 0x0100_0000;
    assert_eq!(codes(&s), vec![IssueCode::InvalidFactionColor]);
}

#[test]
fn custom_loadout_validation_checks_items_names_and_capacity() {
    let mut s = scenario();
    s.loadouts.push(NamedLoadout {
        name: "Marksman".into(),
        entries: vec![
            LoadoutEntry {
                item_id: "rifle".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "rifle-ammo".into(),
                quantity: 30,
            },
        ],
    });
    s.units.push(UnitPlacement {
        id: 1,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 2.5, y: 2.5 },
        doctrine: crate::catalog().default_doctrine.into(),
        group: None,
        loadout: Some(UnitLoadout::Named {
            name: "Marksman".into(),
        }),
        ..Default::default()
    });
    assert!(validate_scenario(&s, false).valid);

    // Missing named loadout is rejected.
    s.units[0].loadout = Some(UnitLoadout::Named {
        name: "Nonexistent".into(),
    });
    assert!(!validate_scenario(&s, false).valid);

    // Overweight inline loadout is rejected.
    s.units[0].loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "entrenching-tool".into(),
            quantity: 25,
        }],
    });
    let overweight = validate_scenario(&s, false);
    assert!(!overweight.valid);
    assert!(overweight
        .issues
        .iter()
        .any(|i| i.message.contains("capacity")));

    // Unknown catalog item is rejected.
    s.units[0].loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "plasma-cannon".into(),
            quantity: 1,
        }],
    });
    let unknown = validate_scenario(&s, false);
    assert!(!unknown.valid);
    assert!(unknown
        .issues
        .iter()
        .any(|i| i.message.contains("unknown catalog item")));
}

#[test]
fn charge_distance_and_skirmish_faction_cap_validation() {
    let mut s = scenario();
    s.units.push(UnitPlacement {
        id: 1,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 2.5, y: 2.5 },
        doctrine: DoctrineOverrides {
            charge_distance: Some(f64::NAN),
            ..DoctrineOverrides::default()
        },
        group: None,
        loadout: None,
        ..Default::default()
    });
    let nan_analysis = analyze_scenario(&s);
    assert!(!nan_analysis.structural_valid);
    assert_eq!(nan_analysis.issues[0].code, IssueCode::NonFiniteValue);

    s.units[0].doctrine.charge_distance = Some(f64::INFINITY);
    assert!(!analyze_scenario(&s).structural_valid);

    // Out-of-range or non-integer charge_distance stays structurally editable but fails validation.
    s.units[0].doctrine.charge_distance = Some(12.5);
    let frac = analyze_scenario(&s);
    assert!(frac.structural_valid);
    assert!(!frac.can_start);
    assert!(frac
        .issues
        .iter()
        .any(|i| i.code == IssueCode::InvalidDoctrine && i.unit_id == Some(1)));

    s.units[0].doctrine.charge_distance = Some(250.0);
    assert!(analyze_scenario(&s)
        .issues
        .iter()
        .any(|i| i.code == IssueCode::InvalidDoctrine && i.unit_id == Some(1)));

    // Skirmish faction cap accepts SKIRMISH_MAX_PER_FACTION and rejects +1.
    let mut cap = Scenario {
        map: ArenaMap::flat(32, 32),
        seed: 1,
        factions: crate::default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let total = SKIRMISH_MAX_PER_FACTION;
    for i in 0..total {
        cap.units.push(UnitPlacement {
            id: i + 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: Point {
                x: (i % 20) as f64 + 1.5,
                y: (i / 20) as f64 + 1.5,
            },
            doctrine: DoctrineOverrides::default(),
            group: None,
            loadout: None,
            ..Default::default()
        });
    }
    cap.units.push(UnitPlacement {
        id: total + 1,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 25.5, y: 25.5 },
        doctrine: DoctrineOverrides::default(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    assert!(validate_skirmish_scenario(&cap, true).valid);

    cap.units.push(UnitPlacement {
        id: total + 2,
        faction: 0,
        definition_id: "infantry".into(),
        position: Point { x: 1.5, y: 15.5 },
        doctrine: DoctrineOverrides::default(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    let over = validate_skirmish_scenario(&cap, true);
    assert!(!over.valid);
    assert!(over
        .issues
        .iter()
        .any(|i| i.code == IssueCode::FactionUnitLimitExceeded));
}
