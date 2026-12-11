//! `maxShootersPerTarget` (schema v5, Sprint D Phase 17): its validation rule. The fire-spreading
//! trial counts opening-volley hits in a fixed number of ticks, so it runs on the instant-fire test
//! soldier in `src/instant_fire_tests/fire_distribution.rs` (remediation PR 4a).

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn doctrine(max_shooters: u32) -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(120.0),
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
        mission: Some(Mission::Hold),
        max_shooters_per_target: Some(max_shooters),
        ..Default::default()
    }
}

fn place(id: u32, faction: u32, at: Point, d: DoctrineOverrides, armed: bool) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: at,
        doctrine: d,
        group: None,
        loadout: (!armed).then(|| UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    }
}

#[test]
fn shooter_limit_must_be_within_its_rule() {
    let mut s = Scenario {
        map: ArenaMap::flat(20, 14),
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, pt(4.5, 5.5), doctrine(17), true),
            place(2, 1, pt(12.5, 6.5), doctrine(0), true),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    };
    assert!(
        !validate_scenario(&s, true).valid,
        "17 exceeds the 0–16 rule"
    );
    s.units[0].doctrine.max_shooters_per_target = Some(16);
    assert!(validate_scenario(&s, true).valid);
}
