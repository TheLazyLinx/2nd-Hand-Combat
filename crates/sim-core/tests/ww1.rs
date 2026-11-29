//! Native integration tests for the 1914 catalog and scale (ADR 0016): conspicuity changes
//! spotting range, and the 384 × 256 map cap validates and analyzes while larger maps are
//! rejected.

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn holding() -> DoctrineOverrides {
    DoctrineOverrides {
        fallback_hp: Some(0.0),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        mission: Some(Mission::Hold),
        ..DoctrineOverrides::default()
    }
}

fn soldier(id: u32, faction: u32, def: &str, at: Point) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: at,
        doctrine: holding(),
        group: None,
        loadout: None,
    }
}

fn scenario(map: ArenaMap, units: Vec<UnitPlacement>) -> Scenario {
    Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        time_limit: None,
    }
}

/// Does a German observer see a 1914 target 340 m away (beyond its 300 m budget against a
/// conspicuity-1.0 uniform)?
fn observer_sees(target_def: &str) -> bool {
    let mut map = ArenaMap::flat(384, 20);
    map.patrol.clear();
    let mut battle = Battle::new(scenario(
        map,
        vec![
            soldier(1, 0, "de-infantry-1914", pt(10.5, 10.5)),
            soldier(2, 1, target_def, pt(350.5, 10.5)),
        ],
    ))
    .unwrap();
    // Far pairs (beyond 50 m) are sight-sampled every 5 ticks, staggered by observer ID.
    for _ in 0..5 {
        battle.step();
    }
    let snap = battle.snapshot();
    let observer = snap.units.iter().find(|u| u.id == 1).unwrap();
    observer
        .contacts
        .iter()
        .any(|c| c.enemy_id == 2 && c.source == ContactSource::Seen)
}

#[test]
fn french_uniform_is_spotted_further_than_feldgrau() {
    // 300 m × 1.25 = 375 m budget against the French uniform; 300 m against feldgrau.
    assert!(
        observer_sees("fr-infantry-1914"),
        "madder-red trousers seen at 340 m"
    );
    assert!(
        !observer_sees("de-infantry-1914"),
        "feldgrau not seen at 340 m"
    );
}

#[test]
fn map_cap_is_384_by_256_and_larger_maps_are_rejected() {
    let units = || {
        vec![
            soldier(1, 0, "fr-infantry-1914", pt(10.5, 10.5)),
            soldier(2, 1, "de-infantry-1914", pt(370.5, 240.5)),
        ]
    };
    let largest = scenario(ArenaMap::flat(384, 256), units());
    assert!(validate_scenario(&largest, true).valid);
    let analysis = analyze_scenario(&largest);
    assert!(analysis.structural_valid && analysis.can_start);
    assert_eq!(analysis.cells.len(), 384 * 256);

    for (w, h) in [(385, 256), (384, 257)] {
        let too_big = scenario(ArenaMap::flat(w, h), units());
        let validation = validate_scenario(&too_big, true);
        assert!(!validation.valid, "{w} × {h} must be rejected");
        let issue = validation
            .issues
            .iter()
            .find(|i| i.code == IssueCode::InvalidMapDimensions)
            .expect("a clear map-dimension issue");
        assert!(issue.message.contains("384") && issue.message.contains("256"));
    }
}

#[test]
fn catalog_lists_1914_units_weapons_and_physical_dimensions() {
    let cat = catalog();
    for id in [
        "fr-infantry-1914",
        "de-infantry-1914",
        "fr-officer-1914",
        "de-officer-1914",
    ] {
        assert!(cat.units.iter().any(|u| u.id == id), "{id} in catalog");
    }
    let item = |id: &str| cat.items.iter().find(|i| i.id == id).unwrap().clone();
    assert_eq!(item("lebel-1886").length_mm, 1303);
    assert_eq!(item("gewehr-98").length_mm, 1250);
    assert_eq!(item("sg-98-bayonet").length_mm, 650);
    assert_eq!(item("c96-red9").weapon_id.as_deref(), Some("c96-red9"));
    assert_eq!(item("sabre-1882").category, ItemCategory::Blade);
}
