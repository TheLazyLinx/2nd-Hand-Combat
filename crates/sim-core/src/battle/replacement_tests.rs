//! Prisoners stay behind when a side goes on to the second of two linked battles, and new men take
//! their places (ADR 0014, amendment of 30 December 2026).

use super::*;
use crate::{
    battle::{platoon_scene::*, Battle},
    unit::Unit,
};

/// The platoon after a battle in which `ids` were taken.
fn after_losing(ids: &[u32]) -> Battle {
    let mut b = finished(platoon());
    for &id in ids {
        edit(&mut b, id, surrender);
    }
    b
}

fn surrender(u: &mut Unit) {
    band(u, crate::morale::Band::Broken, 5.0);
    u.morale.as_mut().unwrap().surrendered = true;
}

fn record(b: &Battle, next: &Scenario) -> EngagementRecord {
    let mut record = b.engagement_record().unwrap();
    record.replace_prisoners(FR, next);
    record
}

fn placed(s: &Scenario, id: u32) -> Option<&UnitPlacement> {
    s.units.iter().find(|u| u.id == id)
}

/// The leader of the first squad and a private of the second. The new men are of their kind, stand
/// in their places and squads, and have IDs that follow on the platoon's own.
#[test]
fn a_new_man_takes_each_prisoners_place_in_his_squad() {
    let mut next = second();
    // Somebody of the enemy's already has the first free ID.
    let mut enemy = placed(&next, GERMAN).unwrap().clone();
    (enemy.id, enemy.position.y) = (61, 80.5);
    next.units.push(enemy);
    let b = after_losing(&[11, 33]);
    let record = record(&b, &next);
    let s = record.muster(FR, next.clone()).unwrap();
    assert_eq!(Vec::from_iter(record.newcomers()), [62, 63]);
    for (gone, new) in [(11, 62), (33, 63)] {
        assert!(placed(&s, gone).is_none(), "#{gone} is a prisoner");
        let (was, now) = (placed(&next, gone).unwrap(), placed(&s, new).unwrap());
        assert_eq!(
            (now.position, now.group, &now.definition_id),
            (was.position, was.group, &was.definition_id)
        );
    }
    let own = s.units.iter().filter(|u| u.faction == FR).count();
    assert_eq!(own, 33, "as many as set out");

    let b = Battle::resume(s, &record, FR).unwrap();
    let man = soldier(&b, 62);
    let morale = man.morale.as_ref().unwrap();
    assert_eq!(morale.kind(), MoraleStateKind::Steady);
    assert_eq!(man.combat.weapons[0].loaded, 8);
    assert_eq!(b.acting_leader(FIRST), Some(12), "an old hand leads");
}

/// The dead, the badly wounded and those who ran leave a gap. A squad taken whole comes back whole,
/// and still does what it was told.
#[test]
fn only_prisoners_are_replaced_even_a_whole_squad() {
    let mut b = after_losing(&Vec::from_iter(31..=45));
    edit(&mut b, 12, kill);
    edit(&mut b, 13, |u| injure(u, InjuryState::Incapacitated));
    edit(&mut b, 14, |u| u.morale.as_mut().unwrap().fled = true);
    let mut next = second();
    let plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::Hold { position: None },
            advance_when: StepCompletion::Immediate,
        }],
        contingencies: vec![],
    });
    next.groups[2].standing_plan = plan.clone();
    let record = record(&b, &next);
    let s = record.muster(FR, next).unwrap();
    let men = |g| s.units.iter().filter(|u| u.group == Some(g)).count();
    assert_eq!((men(FIRST), men(SECOND)), (12, 15));
    let squad = s.groups.iter().find(|g| g.id == SECOND).unwrap();
    assert_eq!(squad.standing_plan, plan);
    Battle::resume(s, &record, FR).unwrap();
}

/// Nobody else may join a squad that fought, and a new man only the squad he was sent to.
#[test]
fn a_new_man_joins_no_squad_but_the_prisoners() {
    let b = after_losing(&[33]);
    let next = second();
    let record = record(&b, &next);
    let s = record.muster(FR, next).unwrap();
    for change in [
        |u: &mut UnitPlacement| u.group = Some(FIRST),
        |u: &mut UnitPlacement| u.id = 70,
    ] {
        let mut s = s.clone();
        change(s.units.iter_mut().find(|u| u.id == 61).unwrap());
        assert!(Battle::resume(s, &record, FR).is_err());
    }
    Battle::resume(s, &record, FR).unwrap();
}
