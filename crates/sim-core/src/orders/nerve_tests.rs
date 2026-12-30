//! The player's officer may be suppressed and pinned, but morale never takes his command away: he
//! neither breaks nor surrenders, whoever he is (ADR 0021 §9, #297).

use crate::{
    battle::{platoon_scene::*, Battle},
    types::*,
    unit::Unit,
};

/// A platoon in the open, `commander` in command for the player if given.
fn start(commander: Option<(u32, u32)>) -> Battle {
    let mut s = platoon();
    if let Some((faction, id)) = commander {
        commanded(&mut s, faction, id);
    }
    Battle::new(s).unwrap()
}

/// Runs `seconds` in which everyone in `ids` loses heart and is under heavy fire all the time.
fn under_pressure(b: &mut Battle, ids: &[u32], seconds: u32) -> Vec<bool> {
    let mut broke = vec![false; ids.len()];
    for _ in 0..seconds * 20 {
        for &id in ids {
            edit(b, id, |u| {
                let m = u.morale.as_mut().unwrap();
                m.pending_loss += 20.0;
                m.pending_suppression += 20.0;
            });
        }
        b.step();
        for (i, &id) in ids.iter().enumerate() {
            broke[i] |= soldier(b, id).is_broken();
        }
    }
    broke
}

fn kind(u: &Unit) -> MoraleStateKind {
    u.morale.as_ref().unwrap().kind()
}

#[test]
fn he_is_pinned_like_anyone_else_but_does_not_break() {
    let mut b = start(Some((FR, 1)));
    assert_eq!(under_pressure(&mut b, &[1, 11], 20), [false, true]);
    assert_eq!(kind(soldier(&b, 1)), MoraleStateKind::Pinned);
    assert_eq!(b.active_commander_id(), Some(1));
    let officer = b.officer_snapshot().unwrap();
    assert!(officer.last_handover.is_none());
}

#[test]
fn officers_nobody_plays_break_as_before() {
    let mut skirmish = start(None);
    assert_eq!(under_pressure(&mut skirmish, &[1], 20), [true]);
    // The player leads the other side.
    let mut opposed = start(Some((DE, GERMAN)));
    let broke = under_pressure(&mut opposed, &[1, GERMAN], 20);
    assert_eq!(broke, [true, false]);
}

#[test]
fn whoever_takes_over_keeps_his_nerve_from_that_moment() {
    let mut b = start(Some((FR, 1)));
    b.step();
    // The orderly is about to break in the very tick in which command falls to him.
    let now = b.tick();
    edit(&mut b, 2, |u| {
        let m = u.morale.as_mut().unwrap();
        (m.morale, m.breaking_at) = (5.0, Some(now));
    });
    edit(&mut b, 1, kill);
    b.step();
    assert_eq!(b.active_commander_id(), Some(2));
    assert!(!soldier(&b, 2).is_broken());
    assert_eq!(under_pressure(&mut b, &[2, 31], 20), [false, true]);
    assert_eq!(b.active_commander_id(), Some(2));
}

/// Three Germans charge a Frenchman who has no heart left to face them.
fn charged(commander: Option<(u32, u32)>) -> (bool, bool) {
    let mut s = platoon();
    s.map.obstacles.clear();
    s.factions[1].doctrine.charge_distance = Some(60.0);
    s.units.retain(|u| [1, GERMAN].contains(&u.id));
    s.groups.truncate(1);
    s.units[1].position = pt(50.5, 58.5);
    for i in 1..3 {
        let mut man = s.units[1].clone();
        (man.id, man.position.y) = (GERMAN + i, 58.5 + 3.0 * f64::from(i));
        s.units.push(man);
    }
    if let Some((faction, id)) = commander {
        commanded(&mut s, faction, id);
    }
    let mut b = Battle::new(s).unwrap();
    let (mut tested, mut gave_way) = (false, false);
    for _ in 0..20 * 20 {
        for u in b.units_mut_for_test() {
            u.combat.set_attack_cooldown(100);
        }
        edit(&mut b, 1, |u| {
            let m = u.morale.as_mut().unwrap();
            m.morale = m.morale.min(m.spec.broken_below);
        });
        b.step();
        let man = soldier(&b, 1);
        tested |= man.morale.as_ref().unwrap().last_shock_tick.is_some();
        gave_way |= man.is_broken() || man.is_surrendered();
        if b.is_finished() || !man.can_act() {
            break;
        }
    }
    (tested, gave_way)
}

#[test]
fn he_stands_when_a_charge_would_break_another_man() {
    assert_eq!(charged(None), (true, true));
    assert_eq!(charged(Some((FR, 1))), (true, false));
}

#[test]
fn he_keeps_his_nerve_in_the_second_battle_too() {
    let mut first = platoon();
    commanded(&mut first, FR, 1);
    let mut first = Battle::new(first).unwrap();
    first.step();
    edit(&mut first, 1, kill);
    first.step();
    finish(&mut first);
    let mut next = second();
    commanded(&mut next, FR, 1);
    let mut b = resumed(&first, next);
    assert_eq!(b.active_commander_id(), Some(2));
    assert_eq!(under_pressure(&mut b, &[2, 31], 20), [false, true]);
    assert_eq!(b.active_commander_id(), Some(2));
}
