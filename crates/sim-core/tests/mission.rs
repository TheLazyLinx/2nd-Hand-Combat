//! Native integration tests for the schema v5 mission doctrine (ADR 0014 §9): `hold` keeps a
//! soldier near its placement while `patrol` (the default, pre-v5 behaviour) advances; the new
//! v5 doctrine fields inherit with provenance and are range-validated.

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn doctrine(mission: Mission, engagement_distance: f64) -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(engagement_distance),
        fallback_hp: Some(0.0),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        mission: Some(mission),
        ..DoctrineOverrides::default()
    }
}

fn soldier(id: u32, faction: u32, at: Point, doctrine: DoctrineOverrides) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: at,
        doctrine,
        group: None,
        loadout: None,
        ..Default::default()
    }
}

/// One soldier of faction 0 with the given mission, facing an enemy that always holds.
fn duel(mission: Mission, enemy_at: Point, engagement_distance: f64) -> Scenario {
    let mut map = ArenaMap::flat(120, 20);
    map.patrol = vec![pt(110.5, 10.5)];
    let mut enemy = soldier(2, 1, enemy_at, doctrine(Mission::Hold, 12.0));
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    Scenario {
        map,
        seed: 4,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            soldier(1, 0, pt(4.5, 10.5), doctrine(mission, engagement_distance)),
            enemy,
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    }
}

fn position_after(scenario: Scenario, seconds: f64) -> (Point, u32) {
    let mut battle = Battle::new(scenario).unwrap();
    for _ in 0..(seconds / 0.05) as usize {
        battle.step();
        if battle.is_finished() {
            break;
        }
    }
    let unit = battle
        .snapshot()
        .units
        .into_iter()
        .find(|u| u.id == 1)
        .unwrap();
    (unit.position, unit.shots_fired)
}

#[test]
fn hold_stays_at_its_placement_while_patrol_advances_with_the_same_seed() {
    let start = pt(4.5, 10.5);
    let enemy = pt(100.5, 10.5);
    // 25 s: in the enemy's view the patrol advances crouched (ADR 0025 §6), at 0.6x walking pace.
    let (patrol_pos, _) = position_after(duel(Mission::Patrol, enemy, 20.0), 25.0);
    let (hold_pos, _) = position_after(duel(Mission::Hold, enemy, 20.0), 25.0);
    assert!(
        dist(patrol_pos, start) > 12.0,
        "patrol advances along its route ({patrol_pos:?})"
    );
    assert!(
        dist(hold_pos, start) <= 10.0 + 1e-6,
        "hold stays within the reposition radius of its placement ({hold_pos:?})"
    );
}

#[test]
fn hold_fires_from_its_post_instead_of_closing_to_engagement_distance() {
    let start = pt(4.5, 10.5);
    // Visible and within rifle range (400 m), beyond both engagement distance (20 m) and reposition radius (10 m).
    let enemy = pt(84.5, 10.5);
    let (patrol_pos, _) = position_after(duel(Mission::Patrol, enemy, 20.0), 20.0);
    let (hold_pos, hold_shots) = position_after(duel(Mission::Hold, enemy, 20.0), 20.0);
    assert!(
        dist(patrol_pos, enemy) < dist(hold_pos, enemy) - 10.0,
        "patrol closes in ({patrol_pos:?}) while hold keeps its distance ({hold_pos:?})"
    );
    assert!(dist(hold_pos, start) <= 10.0 + 1e-6);
    assert!(
        hold_shots > 0,
        "a holding soldier still engages targets in weapon range"
    );
}

#[test]
fn v5_doctrine_fields_inherit_with_provenance_and_default_to_pre_v5_behaviour() {
    let mut scenario = duel(Mission::Patrol, pt(26.5, 10.5), 8.0);
    scenario.units[0].doctrine = DoctrineOverrides::default();
    scenario.factions[0].doctrine = DoctrineOverrides {
        mission: Some(Mission::Hold),
        charge_distance: Some(60.0),
        ..DoctrineOverrides::default()
    };
    let analysis = analyze_scenario(&scenario);
    let resolved = analysis
        .unit_doctrines
        .iter()
        .find(|d| d.unit_id == 1)
        .unwrap();
    assert_eq!(resolved.effective.mission, Mission::Hold);
    assert_eq!(resolved.effective.charge_distance, 60.0);
    assert_eq!(resolved.effective.bayonet, BayonetPolicy::OnCharge);
    assert!(matches!(
        resolved.provenance.mission,
        DoctrineSource::Faction { faction_id: 0, .. }
    ));
    assert_eq!(resolved.provenance.bayonet, DoctrineSource::GameDefault);

    let defaults = catalog().default_doctrine;
    assert_eq!(defaults.mission, Mission::Patrol);
    assert_eq!(defaults.charge_distance, 0.0);
    assert_eq!(defaults.bayonet, BayonetPolicy::OnCharge);
}

#[test]
fn charge_distance_outside_the_doctrine_rule_is_rejected() {
    let mut scenario = duel(Mission::Patrol, pt(26.5, 10.5), 8.0);
    scenario.units[0].doctrine.charge_distance = Some(-5.0);
    let validation = validate_scenario(&scenario, true);
    assert!(!validation.valid);
    assert!(validation
        .issues
        .iter()
        .any(|i| i.code == IssueCode::InvalidDoctrine));
    scenario.units[0].doctrine.charge_distance = Some(f64::NAN);
    assert!(!validate_scenario(&scenario, true).valid);
    scenario.units[0].doctrine.charge_distance = Some(80.0);
    assert!(validate_scenario(&scenario, true).valid);
}
