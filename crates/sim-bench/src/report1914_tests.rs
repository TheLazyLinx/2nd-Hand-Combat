//! Every `report1914` variant builds a scenario that starts, so a long report run cannot fail
//! halfway on a variant that no longer fits its preset (as the 3:1 copies did when the defenders
//! were brought to paper strength), and the 3:1 variants reach three attackers per defender.

use crate::report1914::preset_scenario;
use crate::report1914_variants::sections;
use sim_core::Battle;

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
