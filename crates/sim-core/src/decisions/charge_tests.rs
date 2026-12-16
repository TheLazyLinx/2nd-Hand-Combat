//! `chargeTrigger` (ADR 0032 §1): with the same scenario and seed, `distance` charges a defender
//! inside `chargeDistance` at once, while `enemySuppressed` waits until the defender it sees is
//! down and the fire on it has slackened.

use crate::{battle::Battle, definitions::STEP, types::*, unit::Unit};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn quiet(mission: Mission, charge_distance: f64) -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(8.0),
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
        charge_distance: Some(charge_distance),
        bayonet: Some(BayonetPolicy::Fixed),
        ..DoctrineOverrides::default()
    }
}

/// A rifle with no rounds, and a bayonet: nobody can shoot, so nobody is suppressed.
fn cold_steel() -> Option<UnitLoadout> {
    Some(UnitLoadout::Inline {
        entries: ["test-bayonet-rifle", "test-bayonet"]
            .into_iter()
            .map(|id| LoadoutEntry {
                item_id: id.into(),
                quantity: 1,
            })
            .collect(),
    })
}

/// An attacker (#1) under `trigger` 9 m from a defender (#2) holding in `posture`. Returns
/// whether the attacker charged within 12 s; `suppression`, if given, is laid on the attacker
/// every tick, as fire coming in would.
fn charged(trigger: ChargeTrigger, posture: FirePosture) -> bool {
    charged_under_fire(trigger, posture, None)
}

fn charged_under_fire(
    trigger: ChargeTrigger,
    posture: FirePosture,
    suppression: Option<f64>,
) -> bool {
    let attacker = UnitPlacement {
        doctrine: DoctrineOverrides {
            charge_trigger: Some(trigger),
            ..quiet(Mission::Patrol, 10.0)
        },
        loadout: cold_steel(),
        ..crate::test_builders::soldier(1, 0, "test-rifleman", pt(4.5, 10.5))
    };
    let defender = UnitPlacement {
        doctrine: DoctrineOverrides {
            fire_posture: Some(posture),
            ..quiet(Mission::Hold, 0.0)
        },
        loadout: cold_steel(),
        ..crate::test_builders::soldier(2, 1, "test-rifleman", pt(13.5, 10.5))
    };
    let mut b = Battle::new(Scenario {
        seed: 9,
        ..crate::test_builders::scenario(ArenaMap::flat(32, 20), vec![attacker, defender])
    })
    .unwrap();
    let attacker = |b: &Battle| -> bool {
        let u: &Unit = b
            .units_for_test()
            .iter()
            .find(|u| u.placement.id == 1)
            .unwrap();
        matches!(u.combat.behavior, Behavior::Charging | Behavior::Melee)
    };
    while b.tick() < (12.0 / STEP) as u32 && !b.is_finished() {
        if let Some(s) = suppression {
            let me = b
                .units_mut_for_test()
                .iter_mut()
                .find(|u| u.placement.id == 1);
            me.and_then(|u| u.morale.as_mut()).unwrap().suppression = s;
        }
        b.step();
        if attacker(&b) {
            return true;
        }
    }
    false
}

#[test]
fn distance_charges_a_standing_defender_that_enemy_suppressed_waits_on() {
    assert!(
        charged(ChargeTrigger::Distance, FirePosture::Standing),
        "`distance` charges as soon as he is inside chargeDistance"
    );
    assert!(
        !charged(ChargeTrigger::EnemySuppressed, FirePosture::Standing),
        "`enemySuppressed` withholds the charge from a defender standing up to meet it"
    );
}

#[test]
fn enemy_suppressed_charges_once_the_defender_it_sees_is_down() {
    assert!(
        charged(ChargeTrigger::EnemySuppressed, FirePosture::Prone),
        "a defender lying down, with no fire coming in, is fire superiority won"
    );
}

#[test]
fn enemy_suppressed_waits_while_fire_still_comes_in() {
    let held = crate::decisions::charge::CHARGE_SUPPRESSION_MAX + 15.0;
    assert!(
        !charged_under_fire(
            ChargeTrigger::EnemySuppressed,
            FirePosture::Prone,
            Some(held)
        ),
        "a defender down is not enough while the fire on the attacker has not slackened"
    );
    assert!(
        charged_under_fire(ChargeTrigger::Distance, FirePosture::Prone, Some(held)),
        "`distance` ignores the fire coming in"
    );
}
