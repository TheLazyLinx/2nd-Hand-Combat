//! The Officer Mode log keeps every change of commander, and tells of squads that break, rally or
//! give themselves up, under Commander POV only once the word has reached him (#318).

use crate::{
    battle::{platoon_scene::*, Battle},
    morale::Band,
    types::*,
};

fn commanded_platoon() -> Battle {
    let mut s = platoon();
    commanded(&mut s, FR, 1);
    Battle::new(s).unwrap()
}

/// Kills whoever commands, `times` over, a tick apart.
fn kill_commanders(b: &mut Battle, times: usize) {
    for _ in 0..times {
        let id = b.active_commander_id().expect("somebody commands");
        edit(b, id, kill);
        b.step();
    }
}

fn handovers(b: &Battle) -> Vec<(u32, u32)> {
    let officer = b.officer_snapshot().unwrap();
    let pairs = officer.recent_handovers.iter();
    pairs
        .map(|h| (h.previous_commander_id, h.new_commander_id))
        .collect()
}

#[test]
fn every_change_of_commander_stays_in_the_log_in_order() {
    let mut b = commanded_platoon();
    kill_commanders(&mut b, 4);
    let chain = handovers(&b);
    assert_eq!(chain.len(), 4, "{chain:?}");
    assert_eq!(chain[0].0, 1);
    for pair in chain.windows(2) {
        assert_eq!(
            pair[0].1, pair[1].0,
            "each hands over to the next: {chain:?}"
        );
    }
    // The map announces only the newest.
    let officer = b.officer_snapshot().unwrap();
    assert_eq!(
        officer.last_handover,
        officer.recent_handovers.last().copied()
    );
    let ticks: Vec<u32> = officer.recent_handovers.iter().map(|h| h.tick).collect();
    assert!(ticks.windows(2).all(|t| t[0] < t[1]), "{ticks:?}");
}

#[test]
fn the_second_linked_battle_keeps_its_own_handovers() {
    let mut s = platoon();
    commanded(&mut s, FR, 1);
    let mut first = Battle::new(s).unwrap();
    kill_commanders(&mut first, 1);
    finish(&mut first);
    let mut next = second();
    commanded(&mut next, FR, 1);
    let mut b = resumed(&first, next);
    assert!(handovers(&b).is_empty(), "the first battle's stay with it");
    kill_commanders(&mut b, 2);
    assert_eq!(handovers(&b).len(), 2);
}

fn nerve(b: &Battle, viewer: &Viewer) -> Vec<(u32, SquadNerveKind)> {
    let officer = b.officer_snapshot_for_viewer(viewer).unwrap();
    let events = officer.recent_squad_nerve.iter();
    events.map(|e| (e.group_id, e.kind)).collect()
}

#[test]
fn a_squad_that_breaks_rallies_or_gives_up_is_reported() {
    let mut b = commanded_platoon();
    let all = Viewer::AllSeeing;
    let commander = Viewer::Commander { unit_id: 1 };
    // Seven of fifteen broken is not yet half.
    for id in 11..=17 {
        edit(&mut b, id, |u| band(u, Band::Broken, 5.0));
    }
    b.step();
    assert!(nerve(&b, &all).is_empty());
    edit(&mut b, 18, |u| band(u, Band::Broken, 5.0));
    b.step();
    assert_eq!(nerve(&b, &all), [(FIRST, SquadNerveKind::Broke)]);
    // The commander is told only once the word has reached him.
    assert!(nerve(&b, &commander).is_empty());
    for _ in 0..20 * 20 {
        b.step();
        if !nerve(&b, &commander).is_empty() {
            break;
        }
    }
    assert_eq!(nerve(&b, &commander), [(FIRST, SquadNerveKind::Broke)]);

    for id in 11..=18 {
        edit(&mut b, id, |u| band(u, Band::Shaken, 40.0));
    }
    // Said once the squad's quiet time after the break is over, if not already.
    for _ in 0..6 * 20 {
        b.step();
    }
    let rallied = (FIRST, SquadNerveKind::Rallied);
    assert_eq!(nerve(&b, &all)[1..], [rallied]);

    for id in 31..=45 {
        edit(&mut b, id, |u| {
            u.morale.as_mut().unwrap().surrendered = true
        });
    }
    b.step();
    assert_eq!(
        nerve(&b, &all)[2..],
        [(SECOND, SquadNerveKind::Surrendered)]
    );
}

#[test]
fn nothing_is_said_of_the_enemy_nerve() {
    let mut s = platoon();
    commanded(&mut s, FR, 1);
    let mut enemy = group(9, None, GERMAN);
    enemy.faction = DE;
    s.groups.push(enemy);
    s.units.iter_mut().find(|u| u.id == GERMAN).unwrap().group = Some(9);
    let mut b = Battle::new(s).unwrap();
    edit(&mut b, GERMAN, |u| band(u, Band::Broken, 5.0));
    b.step();
    assert!(nerve(&b, &Viewer::AllSeeing).is_empty());
}

fn told(b: &Battle) -> Vec<(u32, SquadNerveKind)> {
    let officer = b.officer_snapshot_for_viewer(&Viewer::AllSeeing).unwrap();
    let events = officer.recent_squad_nerve.iter();
    events.map(|e| (e.tick, e.kind)).collect()
}

/// A squad that breaks and rallies twice within five seconds has one line for its break; once the
/// five seconds are over, one more says it holds again.
#[test]
fn a_squad_wavering_about_half_broken_does_not_fill_the_log() {
    let mut b = commanded_platoon();
    let set = |b: &mut Battle, to: Band, morale: f64| {
        for id in 11..=18 {
            edit(b, id, |u| band(u, to, morale));
        }
        b.step();
    };
    set(&mut b, Band::Broken, 5.0);
    let broke = b.tick();
    set(&mut b, Band::Shaken, 40.0);
    set(&mut b, Band::Broken, 5.0);
    set(&mut b, Band::Shaken, 40.0);
    assert_eq!(told(&b), [(broke, SquadNerveKind::Broke)]);
    for _ in 0..6 * 20 {
        b.step();
    }
    let quiet = (5.0 / crate::definitions::STEP).round() as u32;
    assert_eq!(
        told(&b),
        [
            (broke, SquadNerveKind::Broke),
            (broke + quiet, SquadNerveKind::Rallied)
        ]
    );
}
