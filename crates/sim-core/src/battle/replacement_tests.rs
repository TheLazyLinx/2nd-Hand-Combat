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
    record.replace_prisoners(FR, next).unwrap();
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

/// `next` with a reinforcement squad, 7, of one man, `id`, who also leads it.
fn reinforced(mut next: Scenario, id: u32) -> Scenario {
    let mut man = placed(&next, 60).unwrap().clone();
    (man.id, man.group, man.position) = (id, Some(7), pt(120.5, 90.5));
    next.units.push(man);
    next.groups.push(group(7, None, id));
    next
}

/// Every soldier ID in both battles and among the new men, once each.
fn all_ids_unique(b: &Battle, s: &Scenario, record: &EngagementRecord) {
    let first = b.units.iter().map(|u| u.placement.id);
    let mut ids: Vec<u32> = first.chain(s.units.iter().map(|u| u.id)).collect();
    ids.sort_unstable();
    ids.dedup();
    let carried = s
        .units
        .iter()
        .filter(|u| b.units.iter().any(|o| o.placement.id == u.id));
    let expected = b.units.len() + s.units.len() - carried.count();
    assert_eq!(ids.len(), expected, "an ID is used twice");
    for new in record.newcomers() {
        assert!(
            b.units.iter().all(|u| u.placement.id != new),
            "#{new} fought the first"
        );
        assert_eq!(s.units.iter().filter(|u| u.id == new).count(), 1);
    }
}

/// The side's largest ID is the largest there is (#338): the new man takes the smallest free one,
/// in the prisoner's squad, and the reinforcement comes too.
#[test]
fn a_prisoner_is_replaced_when_the_largest_id_is_taken() {
    let next = reinforced(second(), u32::MAX);
    Battle::new(next.clone()).unwrap();
    let b = after_losing(&[33]);
    let record = record(&b, &next);
    assert_eq!(Vec::from_iter(record.newcomers()), [3]);
    let s = record.muster(FR, next.clone()).unwrap();
    assert_eq!(placed(&s, 3).unwrap().group, Some(SECOND));
    assert_eq!(placed(&s, u32::MAX).unwrap().group, Some(7));
    all_ids_unique(&b, &s, &record);
    let b2 = Battle::resume(s, &record, FR).unwrap();
    assert_eq!(b2.acting_leader(7), Some(u32::MAX));
}

/// Three prisoners; the IDs just past the side's largest and the smallest ones are taken, on both
/// sides and in both battles. Each new man has an ID of his own, in order, in his prisoner's squad.
#[test]
fn several_prisoners_take_the_ids_that_are_free_in_order() {
    let mut next = reinforced(second(), u32::MAX - 2);
    // The enemy has the largest, and a man of the second battle the first small free one.
    let mut enemy = placed(&next, GERMAN).unwrap().clone();
    (enemy.id, enemy.position.y) = (u32::MAX, 80.5);
    next.units.push(enemy);
    let mut late = placed(&next, GERMAN).unwrap().clone();
    (late.id, late.position.y) = (3, 100.5);
    next.units.push(late);
    let b = after_losing(&[11, 33, 34]);
    let record = record(&b, &next);
    assert_eq!(Vec::from_iter(record.newcomers()), [u32::MAX - 1, 4, 5]);
    let s = record.muster(FR, next.clone()).unwrap();
    for (prisoner, new) in [(11, u32::MAX - 1), (33, 4), (34, 5)] {
        let squad = placed(&next, prisoner).unwrap().group;
        assert_eq!(
            placed(&s, new).unwrap().group,
            squad,
            "#{new} for #{prisoner}"
        );
    }
    all_ids_unique(&b, &s, &record);
    Battle::resume(s, &record, FR).unwrap();
}

#[test]
fn fresh_ids_go_on_past_the_largest_then_from_the_smallest() {
    let taken = BTreeSet::from([1, 2, 4, 8, 9]);
    let ids = |after, last| super::fresh_ids(after, last, &taken).collect::<Vec<_>>();
    assert_eq!(ids(4, 10), [5, 6, 7, 10, 3]);
    assert_eq!(ids(9, 9), [3, 5, 6, 7]);
    assert_eq!(ids(0, 5), [3, 5]);
    let past_the_largest = super::fresh_ids(u32::MAX, u32::MAX, &taken).take(3);
    assert_eq!(past_the_largest.collect::<Vec<_>>(), [3, 5, 6]);
    let full = BTreeSet::from_iter(1..=9);
    assert_eq!(super::fresh_ids(9, 9, &full).next(), None);
}

/// With no ID free there is nobody to send: the refusal names the prisoner. The second battle
/// cannot list four thousand million men, so the search runs out only in `fresh_ids` above.
#[test]
fn a_prisoner_nobody_can_replace_is_refused_plainly() {
    assert_eq!(
        super::assign([11, 33].into_iter(), [70].into_iter()),
        Err("No soldier ID is left for the man who takes prisoner #33's place.".into())
    );
    assert_eq!(
        super::assign([11].into_iter(), [70, 71].into_iter()),
        Ok(vec![(11, 70)])
    );
}
