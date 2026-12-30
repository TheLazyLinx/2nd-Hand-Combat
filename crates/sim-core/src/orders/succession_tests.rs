//! Who takes over from the player's officer: his command group, then any officer, then a squad
//! leader fit to lead, and only then the men who lead squads in a fallen leader's place (ADR 0021
//! §9, #317).

use crate::battle::{platoon_scene::*, Battle};

fn start() -> Battle {
    let mut s = platoon();
    commanded(&mut s, FR, 1);
    let mut b = Battle::new(s).unwrap();
    b.step();
    b
}

/// Who commands after `ids` have fallen one by one.
fn after_the_loss_of(b: &mut Battle, ids: &[u32]) -> Option<u32> {
    for &id in ids {
        edit(b, id, kill);
        b.step();
    }
    b.active_commander_id()
}

#[test]
fn a_fit_squad_leader_comes_before_the_privates_of_a_squad_without_one() {
    let mut b = start();
    assert_eq!(after_the_loss_of(&mut b, &[1]), Some(2), "his orderly");
    assert_eq!(after_the_loss_of(&mut b, &[2]), Some(11), "first squad");
    assert_eq!(after_the_loss_of(&mut b, &[11]), Some(31), "second squad");
    // With every squad leader gone, the acting leader of the first squad.
    assert_eq!(after_the_loss_of(&mut b, &[31]), Some(12));
}

#[test]
fn a_leader_whose_wound_sends_him_back_is_passed_over_while_others_are_fit() {
    let mut b = start();
    edit(&mut b, 11, |u| {
        u.doctrine.fallback_hp = 50.0;
        u.vitals.hp = 40.0;
    });
    assert_eq!(after_the_loss_of(&mut b, &[1, 2]), Some(31));
}

#[test]
fn an_officer_comes_before_the_squad_leaders() {
    let mut s = platoon();
    commanded(&mut s, FR, 1);
    s.units
        .iter_mut()
        .find(|u| u.id == 40)
        .unwrap()
        .definition_id = "fr-officer-1914".into();
    let mut b = Battle::new(s).unwrap();
    b.step();
    assert_eq!(after_the_loss_of(&mut b, &[1, 2]), Some(40));
}

#[test]
fn squads_with_no_command_above_them_follow_the_same_rule() {
    let mut s = platoon();
    s.groups.remove(0);
    for g in &mut s.groups {
        g.parent = None;
    }
    s.units.retain(|u| ![1, 2].contains(&u.id));
    commanded(&mut s, FR, 11);
    let mut b = Battle::new(s).unwrap();
    b.step();
    assert_eq!(after_the_loss_of(&mut b, &[11]), Some(31));
}

#[test]
fn the_second_battle_is_led_by_the_man_the_rule_names() {
    let mut b = start();
    after_the_loss_of(&mut b, &[1, 2]);
    // The first squad leader falls in the last moment: nobody has taken over from him yet.
    edit(&mut b, 11, kill);
    finish(&mut b);
    let mut next = second();
    commanded(&mut next, FR, 1);
    assert_eq!(resumed(&b, next).active_commander_id(), Some(31));
}
