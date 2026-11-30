//! Built-in scenario preset tests: every preset validates and can start, and Bois-le-Comte
//! resolves its forces, command trees, doctrine, and the German leader's Red 9 as authored.

use super::*;
use crate::{analyze_skirmish_scenario, battle::Battle, validate_skirmish_scenario};

fn preset() -> ScenarioPreset {
    scenario_presets()
        .into_iter()
        .find(|p| p.id == "bois-le-comte-1914")
        .expect("Bois-le-Comte preset")
}

#[test]
fn every_scenario_preset_validates_and_can_start() {
    for p in scenario_presets() {
        // The browser checks with Skirmish rules (per-faction cap), so the presets must pass them.
        let validation = validate_skirmish_scenario(&p.scenario, true);
        assert!(validation.valid, "{}: {:?}", p.id, validation.issues);
        let analysis = analyze_skirmish_scenario(&p.scenario);
        assert!(analysis.structural_valid && analysis.can_start, "{}", p.id);
        let errors: Vec<_> = analysis
            .issues
            .iter()
            .filter(|i| i.severity == IssueSeverity::Error)
            .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", p.id);
    }
}

#[test]
fn bois_le_comte_fields_a_french_section_against_a_german_zug() {
    let s = preset().scenario;
    let count = |faction: u32| s.units.iter().filter(|u| u.faction == faction).count();
    assert_eq!(
        (count(0), count(1)),
        (49, 33),
        "lieutenant + 48 v leader + 32"
    );
    assert_eq!((s.map.width, s.map.height), (384, 256));
    assert_eq!(s.time_limit, Some(1800.0));
    for (faction, root, sections, per) in [(0, 1, 4, 12), (1, 100, 4, 8)] {
        let roots: Vec<_> = s
            .groups
            .iter()
            .filter(|g| g.faction == faction && g.parent.is_none())
            .collect();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].id, root);
        let children: Vec<_> = s.groups.iter().filter(|g| g.parent == Some(root)).collect();
        assert_eq!(children.len(), sections);
        for child in children {
            let members = s.units.iter().filter(|u| u.group == Some(child.id)).count();
            assert_eq!(members, per, "{}", child.name);
            assert!(child.leader.is_some());
        }
    }
}

#[test]
fn bois_le_comte_doctrine_and_red9_resolve_as_authored() {
    let s = preset().scenario;
    let analysis = analyze_skirmish_scenario(&s);
    let doctrine = |id: u32| {
        let k = s.units.iter().position(|u| u.id == id).unwrap();
        analysis.unit_doctrines[k].effective.clone()
    };
    // Unit 5 is in the 1re escouade (fire base); unit 30 is in the 3e escouade (assault).
    let base = doctrine(5);
    assert_eq!(base.mission, Mission::Hold);
    assert_eq!(
        (base.engagement_distance, base.charge_distance),
        (400.0, 0.0)
    );
    let assault = doctrine(30);
    assert_eq!(assault.mission, Mission::Patrol);
    assert_eq!(
        (assault.engagement_distance, assault.charge_distance),
        (60.0, 70.0)
    );
    assert!(!assault.fire_while_moving);
    assert_eq!(
        doctrine(1).mission,
        Mission::Patrol,
        "the lieutenant goes with the assault"
    );
    assert_eq!(doctrine(1).engagement_distance, 25.0);
    assert_eq!(doctrine(200).engagement_distance, 50.0);
    assert!(
        analysis
            .issues
            .iter()
            .all(|i| i.code != IssueCode::EngagementDistanceExceedsWeaponRange),
        "officers should not trigger weapon-range warnings: {:?}",
        analysis.issues
    );
    // No village house overlaps the painted village street (rows 127..131).
    assert!(
        s.map
            .obstacles
            .iter()
            .all(|o| o.x + o.width <= 304 || o.y + o.height <= 127 || o.y >= 131),
        "village houses must stay clear of the village street"
    );
    let de = doctrine(205);
    assert_eq!(de.mission, Mission::Hold);
    assert_eq!((de.engagement_distance, de.charge_distance), (400.0, 0.0));

    let battle = Battle::new(s).unwrap();
    let leader = battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == 200)
        .unwrap();
    assert_eq!(
        leader.inventory.held_weapon_spec().map(|w| w.id),
        Some("c96-red9")
    );
}
