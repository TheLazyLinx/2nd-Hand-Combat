//! Who is left for the second of two linked battles, and what they are told to do (#238).

use super::*;
use crate::{
    battle::{platoon_scene::*, Battle},
    morale::Band,
};

fn mustered(b: &Battle, next: Scenario) -> Scenario {
    b.engagement_record().unwrap().muster(FR, next).unwrap()
}

fn ids(s: &Scenario, faction: u32) -> Vec<u32> {
    let own = s.units.iter().filter(|u| u.faction == faction);
    own.map(|u| u.id).collect()
}

fn find(s: &Scenario, id: u32) -> &GroupDefinition {
    s.groups.iter().find(|g| g.id == id).expect("group")
}

/// The French groups in `s`, with their leaders.
fn led(s: &Scenario) -> Vec<(u32, Option<u32>)> {
    let own = s.groups.iter().filter(|g| g.faction == FR);
    own.map(|g| (g.id, g.leader)).collect()
}

#[test]
fn only_fit_men_fight_on_each_in_his_new_place() {
    let mut b = finished(platoon());
    edit(&mut b, 12, kill);
    edit(&mut b, 13, |u| injure(u, InjuryState::Incapacitated));
    edit(&mut b, 14, |u| u.morale.as_mut().unwrap().fled = true);
    edit(&mut b, 15, |u| {
        u.morale.as_mut().unwrap().surrendered = true
    });
    edit(&mut b, 16, |u| band(u, Band::Broken, 5.0));
    edit(&mut b, 17, |u| injure(u, InjuryState::LightlyWounded));
    let s = mustered(&b, second());
    let gone = 12..=16;
    let mut expected: Vec<u32> = ids(&platoon(), FR);
    expected.sort_unstable();
    expected.retain(|id| !gone.contains(id));
    assert_eq!(ids(&s, FR), expected);
    // The German fell in the first battle. The second has its own.
    assert_eq!(ids(&s, DE), [GERMAN]);
    for u in &s.units {
        let authored = second();
        let place = authored.units.iter().find(|a| a.id == u.id).unwrap();
        assert_eq!(u.position, place.position, "man {}", u.id);
    }
}

#[test]
fn a_lost_squad_goes_and_a_lost_leader_is_no_longer_named() {
    let mut b = finished(platoon());
    edit(&mut b, 1, kill);
    for id in 31..=45 {
        edit(&mut b, id, kill);
    }
    let s = mustered(&b, second());
    assert_eq!(led(&s), [(HQ, None), (FIRST, Some(11))]);
    let next = resumed(&b, second());
    assert_eq!(next.acting_leader(HQ), Some(2), "the orderly leads");
}

/// The lieutenant and his orderly are both lost, but their group still holds the squads together.
/// With its squads gone as well, it goes too.
#[test]
fn an_empty_command_group_stays_while_it_has_squads() {
    let mut b = finished(platoon());
    for id in [1, 2] {
        edit(&mut b, id, kill);
    }
    let s = mustered(&b, second());
    let expected = [(HQ, None), (FIRST, Some(11)), (SECOND, Some(31))];
    assert_eq!(led(&s), expected);
    assert_eq!(find(&s, FIRST).parent, Some(HQ));
    resumed(&b, second());

    for id in (11..=25).chain(31..=45) {
        edit(&mut b, id, kill);
    }
    assert_eq!(led(&mustered(&b, second())), []);
    assert_eq!(resumed(&b, second()).unit_count(), 2, "man 60 fights on");
}

/// The first squad waits for word from the second, and loses the rest of its plan with it.
#[test]
fn a_plan_that_waits_on_a_lost_squad_ends_there() {
    let hold = |x, advance_when| OrderStep {
        payload: OrderPayload::Hold {
            position: Some(pt(x, 60.5)),
        },
        advance_when,
    };
    let plan = |steps: Vec<OrderStep>| {
        Some(OrderPlan {
            steps,
            contingencies: vec![],
        })
    };
    let word = StepCompletion::OnGroupStepCompleted {
        group_id: SECOND,
        step_index: 0,
    };
    let mut next = second();
    next.groups[1].standing_plan = plan(vec![
        hold(160.5, word),
        hold(170.5, StepCompletion::Immediate),
    ]);
    next.groups[2].standing_plan = plan(vec![hold(172.5, StepCompletion::Immediate)]);

    let mut first = platoon();
    // What a squad was to do in the first battle is over.
    first.groups[0].standing_plan = plan(vec![hold(20.5, StepCompletion::Immediate)]);
    let mut b = finished(first);
    let both = mustered(&b, next.clone());
    assert_eq!(
        find(&both, FIRST).standing_plan,
        next.groups[1].standing_plan
    );
    assert_eq!(find(&both, HQ).standing_plan, None);

    for id in 31..=45 {
        edit(&mut b, id, kill);
    }
    let alone = mustered(&b, next.clone());
    let left = plan(vec![hold(160.5, StepCompletion::Immediate)]);
    assert_eq!(find(&alone, FIRST).standing_plan, left);
    resumed(&b, next);
}

/// The French attacked on Patrol, in a skirmish line, and charged. They now hold where they are put
/// and do not charge, at every level, and keep the rest of their doctrine. A second battle that
/// attacks can say so.
#[test]
fn the_second_battle_sets_the_mission_charge_distance_and_formation_and_nothing_else() {
    let attack = DoctrineOverrides {
        mission: Some(Mission::Patrol),
        charge_distance: Some(45.0),
        formation: Some(Formation::SkirmishLine),
        ..Default::default()
    };
    let mut first = platoon();
    first.factions[0].doctrine = DoctrineOverrides {
        engagement_distance: Some(222.0),
        ..attack.clone()
    };
    first.groups[1].doctrine = DoctrineOverrides {
        entrench_on_hold: Some(false),
        ..attack.clone()
    };
    for u in first.units.iter_mut().filter(|u| u.faction == FR) {
        u.doctrine = attack.clone();
    }
    let man = first.units.iter_mut().find(|u| u.id == 12).unwrap();
    man.doctrine.engagement_distance = Some(111.0);
    let b = finished(first.clone());

    let resolve = |s: &Scenario, id: u32| {
        let unit = s.units.iter().find(|u| u.id == id).unwrap();
        crate::groups::resolve_unit_doctrine(s, unit).0
    };
    let mut silent = second();
    silent.factions[0].doctrine = DoctrineOverrides::default();
    let mut onward = second();
    onward.factions[0].doctrine = attack.clone();
    for (next, mission, charge, formation) in [
        (second(), Mission::Hold, 0.0, Formation::Loose),
        (silent, Mission::Hold, 0.0, Formation::Loose),
        (onward, Mission::Patrol, 45.0, Formation::SkirmishLine),
    ] {
        let s = mustered(&b, next);
        for u in s.units.iter().filter(|u| u.faction == FR) {
            let before = resolve(&first, u.id);
            let now = resolve(&s, u.id);
            assert_eq!((now.mission, now.charge_distance), (mission, charge));
            let same_task = Doctrine {
                mission,
                charge_distance: charge,
                formation,
                ..before
            };
            assert_eq!(now, same_task, "man {}", u.id);
        }
    }
}

#[test]
fn a_gun_given_to_a_lost_squad_is_given_to_nobody() {
    let mut b = finished(platoon());
    for id in 31..=45 {
        edit(&mut b, id, kill);
    }
    let mut next = second();
    let gun = |id, group| EmplacedWeaponPlacement {
        id,
        definition_id: "mg08-1914".into(),
        position: pt(165.5, 20.5 + f64::from(id)),
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(FR),
        ammo_rounds: 100,
        assigned_group: Some(group),
        ranged_in: None,
    };
    next.emplaced_weapons = vec![gun(1, FIRST), gun(5, SECOND)];
    let s = mustered(&b, next);
    let given: Vec<_> = s
        .emplaced_weapons
        .iter()
        .map(|g| g.assigned_group)
        .collect();
    assert_eq!(given, [Some(FIRST), None]);
}

#[test]
fn a_side_with_nobody_left_or_no_room_for_a_man_cannot_fight_on() {
    let mut b = finished(platoon());
    let mut short = second();
    short.units.retain(|u| u.id != 60);
    let r = b.engagement_record().unwrap();
    assert!(r.muster(FR, short).unwrap_err().contains("#60"));
    r.muster(FR, second()).expect("the record is still good");

    for u in b.units.iter_mut().filter(|u| u.placement.faction == FR) {
        kill(u);
    }
    let r = b.engagement_record().unwrap();
    assert!(r.muster(FR, second()).is_err());
}

/// A fresh squad of four, 71 to 74, beside the platoon.
fn reinforced() -> Scenario {
    let mut s = second();
    s.groups.push(group(RESERVE, Some(HQ), 71));
    for i in 0..4 {
        let at = pt(165.5, 50.5 + 2.0 * f64::from(i));
        let mut man = crate::test_builders::soldier(71 + i, FR, "fr-infantry-1914", at);
        man.group = Some(RESERVE);
        s.units.push(man);
    }
    s
}

const RESERVE: u32 = 4;

/// They come whole and unhurt, under the doctrine of their side, and the squads that fought keep
/// their gaps and their losses.
#[test]
fn reinforcements_come_in_a_squad_of_their_own() {
    let mut first = platoon();
    first.factions[0].doctrine.engagement_distance = Some(222.0);
    let mut b = finished(first);
    for id in [1, 2].into_iter().chain(11..=16).chain(31..=45) {
        edit(&mut b, id, kill);
    }
    let s = mustered(&b, reinforced());
    let expected = [(HQ, None), (FIRST, None), (RESERVE, Some(71))];
    assert_eq!(led(&s), expected);
    assert_eq!(
        ids(&s, FR),
        Vec::from_iter((17..=25).chain([60]).chain(71..=74))
    );

    let next = resumed(&b, reinforced());
    let share = |g| next.morale.share_fallen_for_test(g);
    assert_eq!((share(FIRST), share(RESERVE)), (6.0 / 15.0 * 0.5, 0.0));
    let fresh = next.units.iter().find(|u| u.placement.id == 71).unwrap();
    assert_eq!(fresh.combat.weapons[0].loaded, 8);
    assert_eq!(fresh.sustainment.hydration, 100.0);
    assert_eq!(fresh.doctrine.engagement_distance, 222.0);
    assert_eq!(fresh.doctrine.mission, Mission::Hold);
    // Without them, only those who are left defend.
    assert_eq!(resumed(&b, second()).unit_count(), 11);
}

#[test]
fn nobody_new_joins_a_squad_that_fought() {
    let b = finished(platoon());
    let record = b.engagement_record().unwrap();
    for squad in [Some(FIRST), None] {
        let mut s = reinforced();
        s.units.last_mut().unwrap().group = squad;
        let error = record.muster(FR, s).unwrap_err();
        assert!(error.contains("#74"), "{error}");
        let mut s = record.muster(FR, reinforced()).unwrap();
        let man = s.units.iter_mut().find(|u| u.id == 74).unwrap();
        man.group = squad;
        assert!(Battle::resume(s, &record, FR).is_err());
    }
}
