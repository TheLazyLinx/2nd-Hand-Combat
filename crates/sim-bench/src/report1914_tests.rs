//! Every `report1914` variant builds a scenario that starts, so a long report run cannot fail
//! halfway on a variant that no longer fits its preset (as the 3:1 copies did when the defenders
//! were brought to paper strength), and the 3:1 variants reach three attackers per defender.

use crate::report1914::{bois_le_comte_variants, encounter_variants, preset_scenario};
use crate::report1914_variants::sections;
use sim_core::{analyze_skirmish_scenario, Battle, DoctrineSource, FireDiscipline, Formation};

#[test]
fn every_report_variant_starts_a_battle() {
    for section in sections() {
        for variant in &section.variants {
            let mut scenario = preset_scenario(section.scenario_id);
            (variant.apply)(&mut scenario);
            if let Err(e) = Battle::new(scenario) {
                panic!("{} / {}: {e:?}", section.title, variant.name);
            }
        }
    }
}

#[test]
fn three_to_one_variants_field_three_attackers_per_defender() {
    let mut checked = 0;
    for section in sections() {
        for variant in section.variants.iter().filter(|v| v.name.contains("3:1")) {
            let mut scenario = preset_scenario(section.scenario_id);
            (variant.apply)(&mut scenario);
            let french = scenario.units.iter().filter(|u| u.faction == 0).count();
            let defenders = scenario.units.len() - french;
            assert!(
                french >= 3 * defenders,
                "{} / {}: {french} v {defenders}",
                section.title,
                variant.name
            );
            checked += 1;
        }
    }
    assert!(checked >= 4, "{checked} 3:1 variants");
}

#[test]
fn no_fire_spreading_changes_only_the_shooter_limit_for_every_soldier() {
    let mut scenario = preset_scenario("bois-le-comte-1914");
    // Cover a unit override as well as the authored fire-base group overrides.
    scenario.units[0].doctrine.max_shooters_per_target = Some(2);
    scenario.units[0].doctrine.engagement_distance = Some(120.0);
    let before = analyze_skirmish_scenario(&scenario);
    let variant = bois_le_comte_variants()
        .into_iter()
        .find(|v| v.name == "no fire spreading (both sides)")
        .unwrap();
    (variant.apply)(&mut scenario);
    let after = analyze_skirmish_scenario(&scenario);
    assert!(before.can_start && after.can_start);
    assert_eq!(before.unit_doctrines.len(), scenario.units.len());
    assert_eq!(after.unit_doctrines.len(), scenario.units.len());
    for (mut expected, actual) in before.unit_doctrines.into_iter().zip(after.unit_doctrines) {
        assert_eq!(expected.unit_id, actual.unit_id);
        expected.effective.max_shooters_per_target = 0;
        assert_eq!(
            actual.effective, expected.effective,
            "unit {}",
            actual.unit_id
        );
        assert!(matches!(
            actual.provenance.max_shooters_per_target,
            DoctrineSource::Faction { .. }
        ));
    }
}

#[test]
fn vaux_french_loose_comparison_has_at_will_fire_on_both_sides() {
    let mut scenario = preset_scenario("encounter-1914");
    let variant = encounter_variants()
        .into_iter()
        .find(|v| v.name == "French Loose vs German 1914 Column (both At Will)")
        .unwrap();
    (variant.apply)(&mut scenario);
    let analysis = analyze_skirmish_scenario(&scenario);
    assert!(analysis.can_start);
    assert_eq!(analysis.unit_doctrines.len(), scenario.units.len());
    let mut counts = [0, 0];
    for (unit, resolved) in scenario.units.iter().zip(analysis.unit_doctrines) {
        assert_eq!(unit.id, resolved.unit_id);
        counts[unit.faction as usize] += 1;
        let formation = if unit.faction == 0 {
            Formation::Loose
        } else {
            Formation::Column
        };
        assert_eq!(resolved.effective.formation, formation, "unit {}", unit.id);
        assert_eq!(
            resolved.effective.fire_discipline,
            FireDiscipline::AtWill,
            "unit {}",
            unit.id
        );
    }
    assert_eq!(counts, [61, 73]);
}
