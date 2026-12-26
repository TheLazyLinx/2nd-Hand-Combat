//! Built-in scenario preset tests: every preset validates and can start, and Bois-le-Comte
//! resolves its forces, command trees, doctrine, and the German leader's Pistole 08 as authored.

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
fn bois_le_comte_fields_a_french_section_against_a_german_halbzug() {
    let s = preset().scenario;
    let count = |faction: u32| s.units.iter().filter(|u| u.faction == faction).count();
    assert_eq!(
        (count(0), count(1)),
        (61, 37),
        "lieutenant + 4 escouades of 15 v leader + 4 Gruppen of 9 (H6 paper strength)"
    );
    assert_eq!((s.map.width, s.map.height), (384, 256));
    assert_eq!(s.time_limit, Some(1800.0));
    for (faction, root, sections, per) in [(0, 1, 4, 15), (1, 100, 4, 9)] {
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
fn bois_le_comte_doctrine_and_sidearm_resolve_as_authored() {
    let s = preset().scenario;
    let analysis = analyze_skirmish_scenario(&s);
    let doctrine = |id: u32| {
        let k = s.units.iter().position(|u| u.id == id).unwrap();
        analysis.unit_doctrines[k].effective.clone()
    };
    // Unit 5 is in the 1re escouade (fire base); unit 35 is in the 3e escouade (assault).
    let base = doctrine(5);
    assert_eq!(base.mission, Mission::Hold);
    assert_eq!(
        (base.engagement_distance, base.charge_distance),
        (400.0, 0.0)
    );
    assert_eq!(base.formation, Formation::Line);
    assert_eq!(base.fire_discipline, FireDiscipline::AtWill);
    assert_eq!(base.max_shooters_per_target, 3);
    let assault = doctrine(35);
    assert_eq!(assault.mission, Mission::Patrol);
    assert_eq!(
        (assault.engagement_distance, assault.charge_distance),
        (60.0, 70.0)
    );
    assert!(!assault.fire_while_moving);
    assert_eq!(assault.formation, Formation::SkirmishLine);
    assert_eq!(assault.initiative, Initiative::Low);
    assert_eq!(
        doctrine(1).mission,
        Mission::Patrol,
        "the lieutenant goes with the assault"
    );
    assert_eq!(doctrine(1).engagement_distance, 25.0);
    // Matched to the Pistole 08's 25 m reach, as the French lieutenant's is to his revolver's.
    assert_eq!(doctrine(200).engagement_distance, 25.0);
    assert!(
        analysis
            .issues
            .iter()
            .all(|i| i.code != IssueCode::EngagementDistanceExceedsWeaponRange),
        "officers should not trigger weapon-range warnings: {:?}",
        analysis.issues
    );
    // Village-edge territorial objective owned initially by Germany.
    assert_eq!(s.objective_zones.len(), 1);
    assert_eq!(s.objective_zones[0].initial_owner, Some(1));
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
    assert_eq!(de.formation, Formation::Line);
    assert_eq!(de.fire_discipline, FireDiscipline::AtWill);
    assert_eq!(de.max_shooters_per_target, 3);

    let battle = Battle::new(s).unwrap();
    let leader = battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == 200)
        .unwrap();
    assert_eq!(
        leader.inventory.held_weapon_spec().map(|w| w.id),
        Some("p08-luger"),
        "the 1914 Pistole 08, not the 1916 Red 9 (ADR 0028)"
    );
}

#[test]
fn encounter_1914_starts_in_fog_and_columns_deploy_to_contest_bridge() {
    let preset = scenario_presets()
        .into_iter()
        .find(|p| p.id == "encounter-1914")
        .expect("encounter-1914 preset");
    let s = preset.scenario;
    let count = |faction: u32| s.units.iter().filter(|u| u.faction == faction).count();
    assert_eq!(
        (count(0), count(1)),
        (61, 64),
        "a French section v a German Zug one Gruppe short"
    );
    assert_eq!((s.map.width, s.map.height), (384, 256));
    assert_eq!(s.objective_zones.len(), 1);
    assert_eq!(s.objective_zones[0].initial_owner, None);

    let analysis = analyze_skirmish_scenario(&s);
    assert!(
        analysis.issues.is_empty(),
        "encounter-1914 should have zero errors or warnings: {:?}",
        analysis.issues
    );

    // At tick 0, twin hill crests screen both columns: zero enemy sightings in either Faction POV.
    let mut battle = Battle::new(s.clone()).unwrap();
    assert!(
        battle
            .viewer_contacts(&Viewer::Faction { faction_id: 0 })
            .is_empty(),
        "French column should start in fog of war"
    );
    assert!(
        battle
            .viewer_contacts(&Viewer::Faction { faction_id: 1 })
            .is_empty(),
        "German column should start in fog of war"
    );
    assert!(
        battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .iter()
            .filter(|g| g.group_id != 1 && g.group_id != 100)
            .all(|g| g.formation == Formation::Column),
        "all vanguard squads should start in march Column"
    );

    // Marching forward crests the hills, triggers contact, and deploys columns into SkirmishLine.
    let mut saw_deploy = false;
    let mut saw_contact = false;
    for _ in 0..1600 {
        battle.step();
        if !battle
            .viewer_contacts(&Viewer::Faction { faction_id: 0 })
            .is_empty()
        {
            saw_contact = true;
        }
        if battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .iter()
            .any(|g| g.formation == Formation::SkirmishLine)
        {
            saw_deploy = true;
        }
        if (saw_contact && saw_deploy) || battle.is_finished() {
            break;
        }
    }
    assert!(saw_contact, "vanguard columns should establish contact");
    assert!(
        saw_deploy,
        "contact should trigger Column -> SkirmishLine deployment"
    );

    // Also validates cleanly in Officer Mode for both factions.
    for fid in [0, 1] {
        let mut officer_s = s.clone();
        officer_s.officer_mode = Some(OfficerModeConfig {
            player_faction: fid,
            commander_unit_id: None,
            allow_all_seeing_viewer: false,
        });
        let b = Battle::new(officer_s).expect("Officer Mode starts on encounter-1914");
        assert!(b.active_commander_id().is_some());
    }
}
