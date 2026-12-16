//! Portable scenario schema compatibility (MAP_MAKER.md): older documents deserialize with
//! defaults that keep their behaviour, and the schema v7 Sprint F, v8 (ADR 0026), and v9
//! (ADR 0032) fields round-trip and validate.

use super::*;

#[test]
fn v5_scenario_json_deserializes_with_v6_defaults() {
    let v5_json = r#"{
        "map": {
            "width": 4, "height": 4,
            "surfaces": ["open","open","open","open","open","open","open","open","open","open","open","open","open","open","open","open"],
            "elevations": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
            "obstacles": [], "patrol": []
        },
        "seed": 7,
        "factions": [
            { "id": 0, "name": "North", "color": 3235682, "patrolDirection": "forward", "doctrine": {} },
            { "id": 1, "name": "South", "color": 10637106, "patrolDirection": "reverse", "doctrine": {} }
        ],
        "groups": [],
        "loadouts": [],
        "units": [
            { "id": 1, "faction": 0, "definitionId": "infantry", "position": { "x": 1.5, "y": 1.5 }, "doctrine": { "mission": "hold" } },
            { "id": 2, "faction": 1, "definitionId": "infantry", "position": { "x": 2.5, "y": 2.5 }, "doctrine": {} }
        ],
        "timeLimit": 60
    }"#;
    let scenario: Scenario =
        serde_json::from_str(v5_json).expect("v5 JSON must deserialize cleanly under v6");
    assert!(scenario.objective_zones.is_empty());
    assert!(scenario.officer_mode.is_none());
    let (eff, _) = crate::groups::resolve_unit_doctrine(&scenario, &scenario.units[0]);
    assert_eq!(eff.mission, Mission::Hold);
    assert_eq!(eff.formation, Formation::Loose);
    assert_eq!(eff.fire_discipline, FireDiscipline::AtWill);
    assert_eq!(eff.initiative, Initiative::High);
    assert!(!eff.fire_at_suspected);
    assert!((eff.deployment_inertia - 1.0).abs() < 1e-9);
    assert!(crate::validate_scenario(&scenario, true).valid);
}

/// A 12 × 8 open map with one French squad (leader 1, soldier 2) and one German soldier.
fn v6_document() -> serde_json::Value {
    let (w, h) = (12usize, 8usize);
    serde_json::json!({
        "map": {
            "width": w, "height": h,
            "surfaces": vec!["open"; w * h],
            "elevations": vec![0; (w + 1) * (h + 1)],
            "obstacles": [], "patrol": []
        },
        "seed": 11,
        "factions": [
            { "id": 0, "name": "France", "color": 3235682, "patrolDirection": "forward", "doctrine": {} },
            { "id": 1, "name": "Germany", "color": 10637106, "patrolDirection": "reverse", "doctrine": {} }
        ],
        "groups": [{ "id": 1, "name": "1re escouade", "faction": 0, "leader": 1, "doctrine": {} }],
        "loadouts": [],
        "objectiveZones": [],
        "units": [
            { "id": 1, "faction": 0, "definitionId": "infantry", "position": { "x": 1.5, "y": 1.5 }, "group": 1, "doctrine": {} },
            { "id": 2, "faction": 0, "definitionId": "infantry", "position": { "x": 2.5, "y": 1.5 }, "group": 1, "doctrine": {} },
            { "id": 3, "faction": 1, "definitionId": "infantry", "position": { "x": 10.5, "y": 6.5 }, "doctrine": {} }
        ],
        "timeLimit": 60
    })
}

/// `v6_document` with every schema v7 field authored.
fn v7_document() -> serde_json::Value {
    let mut doc = v6_document();
    doc["emplacedWeapons"] = serde_json::json!([{
        "id": 1, "definitionId": "mg-08", "position": { "x": 3.5, "y": 2.5 },
        "facingRad": 0.5, "initialState": "packed", "initialFaction": 0,
        "ammoRounds": 250, "assignedGroup": 1
    }]);
    doc["units"][0]["officerExperience"] = "veteran".into();
    doc["units"][1]["proficiencies"] = serde_json::json!(["heavyMg"]);
    doc["units"][1]["startingCondition"] = 80.0.into();
    doc["units"][1]["nonBattleCondition"] = "exhausted".into();
    doc["groups"][0]["standingPlan"] = serde_json::json!({
        "steps": [
            { "payload": { "kind": "moveAdvance", "destination": { "x": 6.5, "y": 3.5 } },
              "advanceWhen": { "kind": "onArrival", "radiusM": 2.0 } },
            { "payload": { "kind": "hold", "position": { "x": 6.5, "y": 3.5 } },
              "advanceWhen": { "kind": "immediate" } }
        ],
        "contingencies": [{
            "label": "Plan B",
            "trigger": { "kind": "casualtiesExceedPercent", "percent": 40.0 },
            "steps": [{ "payload": { "kind": "fallBackRally", "destination": { "x": 1.5, "y": 6.5 } },
                        "advanceWhen": { "kind": "onArrival", "radiusM": 2.0 } }]
        }]
    });
    doc
}

fn issue_codes(s: &Scenario) -> Vec<IssueCode> {
    crate::validate_scenario(s, true)
        .issues
        .into_iter()
        .map(|i| i.code)
        .collect()
}

#[test]
fn v6_scenario_json_deserializes_with_v7_defaults() {
    let scenario: Scenario = serde_json::from_value(v6_document()).expect("v6 JSON must load");
    assert!(scenario.emplaced_weapons.is_empty());
    assert!(scenario.groups[0].standing_plan.is_none());
    for u in &scenario.units {
        assert!(u.proficiencies.is_none());
        assert!(u.starting_condition.is_none());
        assert!(u.non_battle_condition.is_none());
        assert!(u.officer_experience.is_none());
    }
    assert!(crate::validate_scenario(&scenario, true).valid);
}

#[test]
fn v7_fields_load_validate_and_round_trip_unchanged() {
    let scenario: Scenario = serde_json::from_value(v7_document()).expect("v7 JSON must load");
    let mount = &scenario.emplaced_weapons[0];
    assert_eq!(mount.definition_id, "mg-08");
    assert_eq!(mount.initial_state, MountStateKind::Packed);
    assert_eq!((mount.ammo_rounds, mount.assigned_group), (250, Some(1)));
    assert_eq!(
        scenario.units[0].officer_experience,
        Some(OfficerExperience::Veteran)
    );
    assert_eq!(
        scenario.units[1].proficiencies,
        Some(vec![WeaponProficiency::HeavyMg])
    );
    assert_eq!(scenario.units[1].starting_condition, Some(80.0));
    assert_eq!(
        scenario.units[1].non_battle_condition,
        Some(NonBattleCondition::Exhausted)
    );
    let plan = scenario.groups[0]
        .standing_plan
        .as_ref()
        .expect("standing plan");
    assert_eq!((plan.steps.len(), plan.contingencies.len()), (2, 1));
    assert!(
        crate::validate_scenario(&scenario, true).valid,
        "{:?}",
        issue_codes(&scenario)
    );

    let written = serde_json::to_value(&scenario).expect("serialize");
    for (path, expected) in [
        ("/emplacedWeapons", &v7_document()["emplacedWeapons"]),
        (
            "/groups/0/standingPlan",
            &v7_document()["groups"][0]["standingPlan"],
        ),
        (
            "/units/1/proficiencies",
            &v7_document()["units"][1]["proficiencies"],
        ),
    ] {
        assert_eq!(
            written.pointer(path),
            Some(expected),
            "{path} changed on save"
        );
    }
    let reread: Scenario = serde_json::from_value(written.clone()).expect("reload");
    assert_eq!(serde_json::to_value(&reread).expect("serialize"), written);
}

#[test]
fn v7_fields_with_invalid_values_are_reported() {
    let mut doc = v7_document();
    doc["units"][1]["startingCondition"] = 0.0.into();
    doc["emplacedWeapons"][0]["assignedGroup"] = 9.into();
    doc["groups"][0]["standingPlan"]["steps"] = serde_json::json!([]);
    let scenario: Scenario = serde_json::from_value(doc).expect("structurally valid JSON");
    let codes = issue_codes(&scenario);
    for expected in [
        IssueCode::InvalidDoctrine,
        IssueCode::UnknownEmplacedWeaponGroup,
        IssueCode::InvalidStandingPlan,
    ] {
        assert!(
            codes.contains(&expected),
            "missing {expected:?} in {codes:?}"
        );
    }
}

/// `v7_document` with every schema v8 field (ADR 0026 §3, §4a) authored at each level.
fn v8_document() -> serde_json::Value {
    let mut doc = v7_document();
    doc["factions"][0]["doctrine"]["fireTempo"] = "deliberate".into();
    doc["groups"][0]["doctrine"]["tempoLatitude"] = "strict".into();
    doc["units"][1]["doctrine"]["fireTempo"] = "rapid".into();
    doc["emplacedWeapons"][0]["rangedIn"] = true.into();
    doc
}

#[test]
fn v7_scenario_json_deserializes_with_v8_defaults() {
    let scenario: Scenario = serde_json::from_value(v7_document()).expect("v7 JSON must load");
    assert_eq!(scenario.emplaced_weapons[0].ranged_in, None);
    for unit in &scenario.units {
        let (eff, _) = crate::groups::resolve_unit_doctrine(&scenario, unit);
        assert_eq!(eff.fire_tempo, FireTempo::Aimed);
        assert_eq!(eff.tempo_latitude, TempoLatitude::Limited);
    }
    assert!(crate::validate_scenario(&scenario, true).valid);
}

#[test]
fn v8_fields_inherit_load_validate_and_round_trip_unchanged() {
    let scenario: Scenario = serde_json::from_value(v8_document()).expect("v8 JSON must load");
    assert_eq!(scenario.emplaced_weapons[0].ranged_in, Some(true));
    let resolved = |i: usize| {
        let (eff, _) = crate::groups::resolve_unit_doctrine(&scenario, &scenario.units[i]);
        (eff.fire_tempo, eff.tempo_latitude)
    };
    // Faction → group → soldier: the leader keeps France's tempo under the squad's latitude, the
    // soldier overrides the tempo, and the German soldier keeps the catalog defaults.
    assert_eq!(resolved(0), (FireTempo::Deliberate, TempoLatitude::Strict));
    assert_eq!(resolved(1), (FireTempo::Rapid, TempoLatitude::Strict));
    assert_eq!(resolved(2), (FireTempo::Aimed, TempoLatitude::Limited));
    assert!(
        crate::validate_scenario(&scenario, true).valid,
        "{:?}",
        issue_codes(&scenario)
    );

    let written = serde_json::to_value(&scenario).expect("serialize");
    for path in [
        "/factions/0/doctrine/fireTempo",
        "/groups/0/doctrine/tempoLatitude",
        "/units/1/doctrine/fireTempo",
        "/emplacedWeapons/0/rangedIn",
    ] {
        assert_eq!(
            written.pointer(path),
            v8_document().pointer(path),
            "{path} changed on save"
        );
    }
    // A placement without `rangedIn` writes none back.
    let v7: Scenario = serde_json::from_value(v7_document()).expect("v7 JSON must load");
    let v7_written = serde_json::to_value(&v7).expect("serialize");
    assert_eq!(v7_written.pointer("/emplacedWeapons/0/rangedIn"), None);
}

#[test]
fn unknown_fire_tempo_or_latitude_values_are_refused() {
    for (path, value) in [("fireTempo", "snap"), ("tempoLatitude", "loose")] {
        let mut doc = v7_document();
        doc["units"][0]["doctrine"][path] = value.into();
        assert!(
            serde_json::from_value::<Scenario>(doc).is_err(),
            "{path} = {value} was accepted"
        );
    }
    let mut doc = v7_document();
    doc["emplacedWeapons"][0]["rangedIn"] = "yes".into();
    assert!(serde_json::from_value::<Scenario>(doc).is_err());
}

/// `v8_document` with the schema v9 doctrine fields (ADR 0032) authored at each level.
fn v9_document() -> serde_json::Value {
    let mut doc = v8_document();
    doc["factions"][0]["doctrine"]["chargeTrigger"] = "enemySuppressed".into();
    doc["groups"][0]["doctrine"]["entrenchOnHold"] = false.into();
    doc["units"][1]["doctrine"]["chargeTrigger"] = "distance".into();
    doc
}

#[test]
fn v8_scenario_json_deserializes_with_v9_defaults() {
    let scenario: Scenario = serde_json::from_value(v8_document()).expect("v8 JSON must load");
    for unit in &scenario.units {
        let (eff, provenance) = crate::groups::resolve_unit_doctrine(&scenario, unit);
        assert_eq!(eff.charge_trigger, ChargeTrigger::Distance);
        assert!(
            eff.entrench_on_hold,
            "soldiers dig in by default, as since ADR 0031"
        );
        assert_eq!(provenance.charge_trigger, DoctrineSource::GameDefault);
        assert_eq!(provenance.entrench_on_hold, DoctrineSource::GameDefault);
    }
}

#[test]
fn v9_fields_inherit_load_validate_and_round_trip_unchanged() {
    let scenario: Scenario = serde_json::from_value(v9_document()).expect("v9 JSON must load");
    let resolved = |i: usize| {
        let (eff, _) = crate::groups::resolve_unit_doctrine(&scenario, &scenario.units[i]);
        (eff.charge_trigger, eff.entrench_on_hold)
    };
    // Faction → group → soldier: the leader keeps France's trigger and his squad's spade order,
    // the soldier overrides the trigger, and the German soldier keeps the catalog defaults.
    assert_eq!(resolved(0), (ChargeTrigger::EnemySuppressed, false));
    assert_eq!(resolved(1), (ChargeTrigger::Distance, false));
    assert_eq!(resolved(2), (ChargeTrigger::Distance, true));
    assert!(
        crate::validate_scenario(&scenario, true).valid,
        "{:?}",
        issue_codes(&scenario)
    );
    let written = serde_json::to_value(&scenario).expect("serialize");
    for path in [
        "/factions/0/doctrine/chargeTrigger",
        "/groups/0/doctrine/entrenchOnHold",
        "/units/1/doctrine/chargeTrigger",
    ] {
        assert_eq!(
            written.pointer(path),
            v9_document().pointer(path),
            "{path} changed on save"
        );
    }
    // A doctrine that leaves them out writes none back.
    let v8: Scenario = serde_json::from_value(v8_document()).expect("v8 JSON must load");
    let v8_written = serde_json::to_value(&v8).expect("serialize");
    assert_eq!(v8_written.pointer("/units/0/doctrine/chargeTrigger"), None);
    assert_eq!(
        v8_written.pointer("/groups/0/doctrine/entrenchOnHold"),
        None
    );
}

#[test]
fn unknown_charge_trigger_or_non_boolean_entrench_values_are_refused() {
    for (path, value) in [
        ("chargeTrigger", serde_json::json!("suppressed")),
        ("entrenchOnHold", serde_json::json!("yes")),
    ] {
        let mut doc = v8_document();
        doc["units"][0]["doctrine"][path] = value.clone();
        assert!(
            serde_json::from_value::<Scenario>(doc).is_err(),
            "{path} = {value} was accepted"
        );
    }
}
