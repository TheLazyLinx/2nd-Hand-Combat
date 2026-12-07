//! Wire doctrine serde tests: absent new fields take their defaults, and partial groups are rejected.

use super::*;
#[test]
fn absent_new_fields_receive_defaults_but_partial_groups_are_rejected() {
    let legacy = r#"{"engagementDistance":8,"fallbackHp":30,"positionPreference":"balanced","routePreference":"fastest"}"#;
    let d: Doctrine = serde_json::from_str(legacy).unwrap();
    assert_eq!(d.grenades.policy, GrenadePolicy::Clusters);
    assert_eq!(d.medical.policy, MedicalPolicy::OutOfContact);
    assert_eq!(d.out_of_ammo_behavior, OutOfAmmoBehavior::Withdraw);
    assert!(!d.fire_while_moving);
    assert_eq!(d.mission, Mission::Patrol);
    assert_eq!(d.charge_distance, 0.0);
    assert_eq!(d.bayonet, BayonetPolicy::OnCharge);
    assert_eq!(d.max_shooters_per_target, 0);
    assert!(!d.fire_at_suspected);
    assert_eq!(d.formation, Formation::Loose);
    assert_eq!(d.formation_spacing, 0.0);
    assert!(!d.formation_over_cover);
    assert_eq!(d.fire_discipline, FireDiscipline::AtWill);
    assert_eq!(d.initiative, Initiative::High);
    assert_eq!(d.deployment_inertia, 1.0);
    let partial = r#"{"engagementDistance":8,"fallbackHp":30,"positionPreference":"balanced","routePreference":"fastest","medical":{"policy":"never"}}"#;
    assert!(serde_json::from_str::<Doctrine>(partial).is_err());
}
