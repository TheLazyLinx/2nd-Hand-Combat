//! Officer handover, field crew casualties and training in live battles.
use super::*;
use crate::test_builders::{hold_soldier, scenario};

#[test]
fn dead_commander_cannot_release_battery_before_handover() {
    let mut s = scenario(
        ArenaMap::flat(80, 40),
        vec![
            hold_soldier(1, 0, "fr-officer-1914", Point { x: 4., y: 5. }, None),
            hold_soldier(2, 0, "fr-officer-1914", Point { x: 6., y: 5. }, None),
            hold_soldier(3, 1, "de-infantry-1914", Point { x: 74., y: 35. }, None),
        ],
    );
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    s.map.battlefield = Some(Battlefield {
        rooms: vec![],
        batteries: vec![Battery {
            gun: "canon-75".into(),
            rounds: 2,
            interval_seconds: 5,
            hold_for_orders: true,
            ..Default::default()
        }],
    });
    let mut b = Battle::new(s).unwrap();
    let order = OrderInput {
        target: OrderTarget::CommanderSelf,
        payload: OrderPayload::RequestFire {
            center: Point { x: 40., y: 20. },
        },
        plan: None,
    };
    b.units[0].vitals.hp = 0.;
    let err = b.check_order(&order).unwrap_err();
    assert_eq!(b.queue_order(order.clone()), Err(err));
    assert!(b.order_log().is_empty());
    assert!(b.scenario.map.battlefield.as_ref().unwrap().batteries[0].hold_for_orders);
    b.step();
    assert_eq!(b.queue_order(order), Ok(1));
    assert_eq!(b.order_log()[0].issuer_unit_id, 2);
}

#[test]
fn field_teams_replace_casualties_before_pulling_the_officer_onto_the_gun() {
    let s = crate::catalog()
        .scenarios
        .into_iter()
        .find(|p| p.id == "hamlet-1914")
        .unwrap()
        .scenario;
    let mut b = Battle::new(s).unwrap();
    b.step();
    for (gun, leader) in [(2, 250), (3, 70)] {
        let snapshot = b.snapshot();
        let m = snapshot
            .emplaced_weapons
            .iter()
            .find(|m| m.id == gun)
            .unwrap();
        assert_eq!(m.crew_ids.len(), 6);
        assert_eq!(m.gunner_id, Some(leader + 1));
        assert_eq!(m.loader_id, Some(leader + 2));
        for id in &m.crew_ids {
            let u = b.units.iter().find(|u| u.placement.id == *id).unwrap();
            assert!(u.has_proficiency(WeaponProficiency::FieldArtillery));
            assert!(!u.has_proficiency(WeaponProficiency::HeavyMg));
        }
        b.units
            .iter_mut()
            .find(|u| u.placement.id == leader + 1)
            .unwrap()
            .vitals
            .hp = 0.;
        b.step();
        let snapshot = b.snapshot();
        let m = snapshot
            .emplaced_weapons
            .iter()
            .find(|m| m.id == gun)
            .unwrap();
        assert_eq!(m.gunner_id, Some(leader + 2));
        assert!(m
            .loader_id
            .is_some_and(|id| id > leader + 2 && id <= leader + 5));
        for u in &mut b.units {
            if (leader + 2..=leader + 5).contains(&u.placement.id) {
                u.vitals.hp = 0.;
            }
        }
        b.step();
        assert_eq!(
            b.snapshot()
                .emplaced_weapons
                .iter()
                .find(|m| m.id == gun)
                .unwrap()
                .gunner_id,
            Some(leader)
        );
    }
}

#[test]
fn field_training_beats_a_closer_mg_specialist_and_respects_overrides() {
    let mut s = crate::catalog()
        .scenarios
        .into_iter()
        .find(|p| p.id == "hamlet-1914")
        .unwrap()
        .scenario;
    s.units
        .iter_mut()
        .find(|u| u.id == 71)
        .unwrap()
        .definition_id = "fr-mg-crew-1914".into();
    s.units
        .iter_mut()
        .find(|u| u.id == 72)
        .unwrap()
        .proficiencies = Some(vec![]);
    let mut b = Battle::new(s).unwrap();
    b.step();
    let snapshot = b.snapshot();
    let gun = snapshot
        .emplaced_weapons
        .iter()
        .find(|m| m.id == 3)
        .unwrap();
    assert_eq!(gun.gunner_id, Some(73));
    assert_eq!(gun.loader_id, Some(74));
}

/// The mill hamlet's 75 stands hull-down behind the crest: it opens fire before the ridge can
/// pin its crew, and is still in action half a minute later.
#[test]
fn the_hamlets_75_is_not_swept_from_its_place_at_the_start() {
    let hamlet = crate::catalog().scenarios.into_iter();
    let mut s = hamlet
        .filter(|p| p.id == "hamlet-1914")
        .map(|p| p.scenario)
        .next()
        .unwrap();
    let mut in_action = 0;
    for seed in 1..=3 {
        s.seed = seed;
        let mut b = Battle::new(s.clone()).unwrap();
        for _ in 0..600 {
            b.step();
        }
        let guns = b.snapshot().emplaced_weapons;
        let gun = guns.iter().find(|m| m.id == 3).unwrap();
        in_action += u32::from(gun.shots_fired >= 2 && gun.crew_ids.len() >= 4);
    }
    assert!(in_action >= 2, "in action in {in_action} of 3 battles");
}
