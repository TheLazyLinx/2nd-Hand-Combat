//! Native tests for editor analysis: blocked patrol points, steep transitions, structure checks
//! before terrain queries, and engagement-distance warnings.

use super::tests::scenario;
use super::*;

#[test]
fn analysis_reports_each_blocked_patrol_location() {
    let mut s = scenario();
    s.map = ArenaMap::flat(3, 2);
    s.map.obstacles.push(Obstacle {
        x: 1,
        y: 0,
        width: 1,
        height: 2,
        height_metres: 1.0,
    });
    s.map.patrol = vec![Point { x: 1.5, y: 0.5 }, Point { x: 1.5, y: 1.5 }];
    let result = analyze_scenario(&s);
    let positions: Vec<_> = result
        .issues
        .iter()
        .filter(|i| i.message.contains("Patrol points"))
        .map(|i| i.position)
        .collect();
    assert_eq!(
        positions,
        vec![Some(s.map.patrol[0]), Some(s.map.patrol[1])]
    );
}

#[test]
fn full_size_analysis_handles_many_obstacles_and_patrol_points() {
    let mut s = scenario();
    s.map = ArenaMap::flat(128, 128);
    for y in 0..128 {
        for x in 0..128 {
            if (x + y) % 2 == 0 {
                s.map.obstacles.push(Obstacle {
                    x,
                    y,
                    width: 1,
                    height: 1,
                    height_metres: 1.0,
                });
            }
            s.map.patrol.push(Point {
                x: x as f64 + 0.5,
                y: y as f64 + 0.5,
            });
        }
    }
    let result = analyze_scenario(&s);
    assert!(result.structural_valid);
    assert_eq!(result.cells.len(), 128 * 128);
    assert!(!result.can_start);
}

#[test]
fn analysis_rejects_unsafe_structure_before_terrain_queries() {
    let mut s = scenario();
    s.map.elevations.clear();
    let result = analyze_scenario(&s);
    assert!(!result.structural_valid && !result.can_start);
    assert!(result.cells.is_empty());
}

#[test]
fn analysis_keeps_invalid_layout_editable_and_warns_about_regions() {
    let mut s = scenario();
    s.map = ArenaMap::flat(3, 2);
    s.map.obstacles.push(Obstacle {
        x: 1,
        y: 0,
        width: 1,
        height: 2,
        height_metres: 1.0,
    });
    s.map.patrol.push(Point { x: 1.5, y: 0.5 });
    let result = analyze_scenario(&s);
    assert!(result.structural_valid && !result.can_start);
    assert!(!result.cells[1].traversable);
    assert!(result
        .issues
        .iter()
        .any(|i| i.severity == IssueSeverity::Error
            && i.code == IssueCode::BlockedPatrolPoint
            && i.position == Some(Point { x: 1.5, y: 0.5 })));
    assert!(result
        .issues
        .iter()
        .any(|i| i.severity == IssueSeverity::Warning && i.code == IssueCode::DisconnectedRegions));
}

#[test]
fn analysis_reports_steep_transitions_and_empty_patrol() {
    let mut s = scenario();
    s.map = ArenaMap::flat(3, 2);
    for y in 0..=2 {
        s.map.elevations[y * 4 + 1] = 2.0;
    }
    let result = analyze_scenario(&s);
    assert!(!result.steep_edges.is_empty());
    assert!(result
        .issues
        .iter()
        .any(|i| i.severity == IssueSeverity::Warning && i.code == IssueCode::NoPatrolPoints));
    assert!(result.issues.iter().any(|i| {
        i.severity == IssueSeverity::Warning && i.code == IssueCode::SteepTransitions
    }));
}

#[test]
fn analysis_warns_when_engagement_distance_exceeds_weapon_range() {
    let mut s = scenario();
    let mut d = crate::catalog().default_doctrine;
    d.engagement_distance = 8.0;
    s.units = vec![
        UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: d.clone().into(),
            group: None,
            loadout: Some(UnitLoadout::Inline {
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
            }),
            ..Default::default()
        },
        UnitPlacement {
            id: 2,
            faction: 2,
            definition_id: "infantry".into(),
            position: Point { x: 10.5, y: 2.5 },
            doctrine: d.into(),
            group: None,
            loadout: None,
            ..Default::default()
        },
    ];
    assert!(validate_scenario(&s, true).valid);
    let analysis = analyze_scenario(&s);
    assert!(analysis.structural_valid && analysis.can_start);
    let warnings: Vec<_> = analysis
        .issues
        .iter()
        .filter(|i| i.code == IssueCode::EngagementDistanceExceedsWeaponRange)
        .collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, IssueSeverity::Warning);
    assert_eq!(warnings[0].unit_id, Some(1));
    assert_eq!(warnings[0].position, Some(Point { x: 2.5, y: 2.5 }));

    s.units[0].doctrine.engagement_distance = Some(5.0);
    let cleared = analyze_scenario(&s);
    assert!(cleared
        .issues
        .iter()
        .all(|i| i.code != IssueCode::EngagementDistanceExceedsWeaponRange));
}

#[test]
fn analysis_warns_when_inherited_engagement_distance_exceeds_weapon_range() {
    let mut s = scenario();
    s.groups = vec![GroupDefinition {
        id: 10,
        name: "Carbine Section".into(),
        faction: 1,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            engagement_distance: Some(9.0),
            ..DoctrineOverrides::default()
        },
        standing_plan: None,
    }];
    s.units = vec![
        UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: DoctrineOverrides::default(),
            group: Some(10),
            loadout: Some(UnitLoadout::Inline {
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
            }),
            ..Default::default()
        },
        UnitPlacement {
            id: 2,
            faction: 2,
            definition_id: "infantry".into(),
            position: Point { x: 10.5, y: 2.5 },
            doctrine: DoctrineOverrides::default(),
            group: None,
            loadout: None,
            ..Default::default()
        },
    ];
    let analysis = analyze_scenario(&s);
    assert!(analysis.can_start);
    assert!(analysis.issues.iter().any(|i| {
        i.code == IssueCode::EngagementDistanceExceedsWeaponRange
            && i.severity == IssueSeverity::Warning
            && i.unit_id == Some(1)
    }));
}
