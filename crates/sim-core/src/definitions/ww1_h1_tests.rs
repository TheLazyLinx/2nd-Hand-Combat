//! ADR 0028 catalog tests: the Pistole 08 as the German default, the Berthier carbine's en-bloc
//! clip, who carries field binoculars, NCOs in squad-leader slots, and the retired 1916 Red 9 still
//! loading for custom scenarios. A child of `ww1_tests` to share its battle helpers.

use super::*;
use crate::definitions::{catalog, unit_spec, ww1::ITEM_BINOCULARS};

fn held_weapon(definition_id: &str) -> Option<&'static str> {
    Unit::new(crate::test_builders::soldier(
        1,
        0,
        definition_id,
        pt(10.5, 10.5),
    ))
    .inventory
    .held_weapon_spec()
    .map(|w| w.id)
}

#[test]
fn the_pistole_08_is_the_german_officer_and_mg_crew_sidearm() {
    assert_eq!(held_weapon("de-officer-1914"), Some("p08-luger"));
    assert_eq!(held_weapon("de-mg-crew-1914"), Some("p08-luger"));
    assert_eq!(held_weapon("fr-officer-1914"), Some("m1892-revolver"));
}

#[test]
fn p08_changes_a_whole_eight_round_magazine() {
    let (shots, reloads) = sustained_fire("de-officer-1914", 20.0, 30.0);
    assert!(shots > 8, "fires through at least one magazine: {shots}");
    assert!(!reloads.is_empty());
    // 3.0 s per magazine, 8 rounds at a time, only into an empty pistol.
    assert!(
        reloads.iter().all(|&(_, n, cd)| n == 8 && cd == 60),
        "{reloads:?}"
    );
}

#[test]
fn berthier_loads_three_round_en_bloc_clips_only_when_empty() {
    let kit = loadout(&[("berthier-1892", 1), ("8mm-lebel", 30)]);
    let (shots, reloads) = sustained_fire_with("fr-infantry-1914", kit, 100.0, 60.0);
    assert!(shots > 3, "{shots}");
    assert!(!reloads.is_empty());
    // A Mannlicher clip goes in whole, 3.0 s, and cannot top up a part-filled magazine.
    assert!(
        reloads.iter().all(|&(_, n, cd)| n == 3 && cd == 60),
        "{reloads:?}"
    );
}

#[test]
fn officers_carry_field_binoculars_and_other_soldiers_do_not() {
    let carries = |def: &str| {
        Unit::new(crate::test_builders::soldier(1, 0, def, pt(10.5, 10.5)))
            .inventory
            .count_item(ITEM_BINOCULARS)
    };
    assert_eq!(carries("fr-officer-1914"), 1);
    assert_eq!(carries("de-officer-1914"), 1);
    for def in [
        "fr-infantry-1914",
        "de-infantry-1914",
        "fr-nco-1914",
        "de-nco-1914",
        "fr-mg-crew-1914",
        "de-mg-crew-1914",
    ] {
        assert_eq!(carries(def), 0, "{def}");
    }
}

#[test]
fn ncos_are_steadier_than_privates_and_less_than_officers() {
    let discipline = |def: &str| {
        unit_spec(def)
            .and_then(|s| s.morale)
            .map(|m| m.discipline)
            .unwrap()
    };
    for (private, nco, officer) in [
        ("fr-infantry-1914", "fr-nco-1914", "fr-officer-1914"),
        ("de-infantry-1914", "de-nco-1914", "de-officer-1914"),
    ] {
        // Lower discipline scales morale loss down: steadier.
        assert!(discipline(officer) < discipline(nco), "{nco}");
        assert!(discipline(nco) < discipline(private), "{nco}");
        assert_eq!(
            held_weapon(nco),
            held_weapon(private),
            "NCOs carry the rifle"
        );
    }
}

#[test]
fn rifle_squad_templates_are_led_by_ncos() {
    let leader_of = |id: &str| {
        catalog()
            .squad_templates
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.members.iter().find(|m| m.leader))
            .map(|m| m.definition_id.clone())
    };
    assert_eq!(
        leader_of("fr-escouade-1914").as_deref(),
        Some("fr-nco-1914")
    );
    assert_eq!(leader_of("de-gruppe-1914").as_deref(), Some("de-nco-1914"));
}

#[test]
fn no_built_in_1914_squad_is_led_by_a_private() {
    for preset in catalog().scenarios {
        let s = &preset.scenario;
        for g in &s.groups {
            let Some(leader) = g.leader else { continue };
            let def = &s
                .units
                .iter()
                .find(|u| u.id == leader)
                .unwrap()
                .definition_id;
            assert!(
                !matches!(def.as_str(), "fr-infantry-1914" | "de-infantry-1914"),
                "{}: {} is led by a private",
                preset.name,
                g.name
            );
        }
    }
}

#[test]
fn the_1916_red_9_still_loads_for_custom_scenarios() {
    let placement = UnitPlacement {
        loadout: loadout(&[("c96-red9", 1), ("9mm-parabellum", 20)]),
        ..place(
            1,
            0,
            "de-officer-1914",
            pt(10.5, 10.5),
            doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
        )
    };
    let b = battle(64, vec![placement, dummy(2, pt(40.5, 10.5))]);
    assert_eq!(
        unit(&b, 1).inventory.held_weapon_spec().map(|w| w.id),
        Some("c96-red9")
    );
}
