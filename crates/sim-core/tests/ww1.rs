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
        ..Default::default()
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
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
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
    // Far pairs (beyond 50 m) are sight-sampled every 10 ticks, staggered by observer ID.
    for _ in 0..10 {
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

/// IDs of soldiers in a line of twenty that moved during the first `ticks` steps.
fn movers_after(def: &str, ticks: u32) -> Vec<u32> {
    let mut map = ArenaMap::flat(120, 40);
    map.patrol = vec![pt(60.5, 35.5), pt(60.5, 5.5)];
    let units: Vec<_> = (1..=20)
        .map(|id| UnitPlacement {
            doctrine: DoctrineOverrides {
                engagement_distance: Some(20.0),
                ..DoctrineOverrides::default()
            },
            ..soldier(id, 0, def, pt(10.5 + 2.0 * id as f64, 20.5))
        })
        .chain([soldier(50, 1, def, pt(110.5, 2.5))])
        .collect();
    let starts: Vec<_> = units.iter().map(|u| (u.id, u.position)).collect();
    let mut battle = Battle::new(scenario(map, units)).unwrap();
    for _ in 0..ticks {
        battle.step();
    }
    let snap = battle.snapshot();
    starts
        .iter()
        .filter(|(id, start)| {
            *id <= 20
                && snap.units.iter().any(|u| {
                    u.id == *id
                        && (u.position.x - start.x).abs() + (u.position.y - start.y).abs() > 1e-9
                })
        })
        .map(|(id, _)| *id)
        .collect()
}

#[test]
fn first_1914_decisions_are_staggered_while_legacy_soldiers_all_start_at_once() {
    // Normalized infantry and 1914 infantry both spread first decisions over the 20-tick quiet
    // cadence using coprime phase interleaving: tick 1 wakes only IDs with (1 + 7*id) % 20 == 0.
    assert_eq!(movers_after("fr-infantry-1914", 1), vec![17]);
    assert_eq!(movers_after("fr-infantry-1914", 20).len(), 20);
    assert_eq!(movers_after("infantry", 1), vec![17]);
    assert_eq!(movers_after("infantry", 20).len(), 20);
}

/// Validation and analysis issues for a soldier at `engagement` metres.
fn engagement_issues(def: &str, engagement: f64) -> (bool, Vec<IssueCode>) {
    let mut units = vec![
        soldier(1, 0, def, pt(10.5, 10.5)),
        soldier(2, 1, def, pt(370.5, 240.5)),
    ];
    units[0].doctrine.engagement_distance = Some(engagement);
    let s = scenario(ArenaMap::flat(384, 256), units);
    let valid = validate_scenario(&s, true).valid;
    let codes = analyze_scenario(&s).issues.iter().map(|i| i.code).collect();
    (valid, codes)
}

#[test]
fn engagement_distance_reaches_rifle_range_and_warns_past_the_weapon() {
    for rifle_unit in ["infantry", "fr-infantry-1914"] {
        let (valid, codes) = engagement_issues(rifle_unit, 300.0);
        assert!(
            valid,
            "300 m is a valid rifle engagement distance for {rifle_unit}"
        );
        assert!(!codes.contains(&IssueCode::EngagementDistanceExceedsWeaponRange));
        let (valid, codes) = engagement_issues(rifle_unit, 401.0);
        assert!(
            !valid && codes.contains(&IssueCode::InvalidDoctrine),
            "401 m is rejected for {rifle_unit}"
        );
    }
    // Short-range sidearms (25 m revolver) accept more but warn that the soldier will close to 25 m.
    let (valid, codes) = engagement_issues("fr-officer-1914", 30.0);
    assert!(valid && codes.contains(&IssueCode::EngagementDistanceExceedsWeaponRange));
}
