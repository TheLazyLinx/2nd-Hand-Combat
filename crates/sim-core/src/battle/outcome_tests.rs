//! A battle's result accounts for every man once, as its record does (#311), says how many of the
//! survivors are broken or shaken and who broke or rallied along the way (#311, #324), and counts a
//! broken man who reached his edge in the last movement as fled (#313).

use super::{record::Fate, Battle};
use crate::{
    battle::platoon_scene::*,
    morale::{Band, Rallied},
    test_builders::{hold_soldier, scenario},
    types::*,
};

fn side(result: &BattleResult, faction: u32) -> FactionResult {
    let found = result.factions.iter().find(|f| f.faction == faction);
    found.expect("the side in the result").clone()
}

/// Every man of `faction` in the record's squads, added up.
fn record_totals(b: &Battle, faction: u32) -> super::record::SquadTally {
    let record = b.engagement_record().expect("a finished battle");
    let mut all = super::record::SquadTally::default();
    for s in record.squads().iter().filter(|s| s.faction == faction) {
        all.started += s.started;
        all.fit += s.fit;
        all.fit_shaken += s.fit_shaken;
        all.broken += s.broken;
        all.killed += s.killed;
        all.incapacitated += s.incapacitated;
        all.fled += s.fled;
        all.surrendered += s.surrendered;
    }
    all
}

#[test]
fn the_result_counts_each_man_once_as_the_record_does() {
    let mut b = Battle::new(platoon()).unwrap();
    edit(&mut b, 11, kill);
    edit(&mut b, 12, |u| injure(u, InjuryState::Incapacitated));
    edit(&mut b, 13, |u| {
        u.morale.as_mut().unwrap().fled = true;
        kill(u);
    });
    edit(&mut b, 14, |u| u.morale.as_mut().unwrap().fled = true);
    edit(&mut b, 15, |u| {
        band(u, Band::Broken, 5.0);
        u.morale.as_mut().unwrap().surrendered = true;
    });
    edit(&mut b, 16, |u| band(u, Band::Broken, 5.0));
    // A lightly wounded man who runs is broken, not walking wounded alone.
    edit(&mut b, 19, |u| {
        injure(u, InjuryState::LightlyWounded);
        band(u, Band::Broken, 5.0);
    });
    edit(&mut b, 17, |u| {
        injure(u, InjuryState::LightlyWounded);
        band(u, Band::Shaken, 45.0);
        u.morale.as_mut().unwrap().rallied = Some(Rallied {
            tick: 0,
            share_fallen: 0.2,
        });
    });
    edit(&mut b, 18, |u| band(u, Band::Shaken, 45.0));
    finish(&mut b);
    let fr = side(b.result().unwrap(), FR);
    let rec = record_totals(&b, FR);
    assert_eq!(
        (fr.kia, fr.wia, fr.fled, fr.surrendered, fr.broken),
        (
            rec.killed,
            rec.incapacitated,
            rec.fled,
            rec.surrendered,
            rec.broken
        )
    );
    // 16 and 19; 17 rallied; and those the losses around them have just shaken.
    assert_eq!(fr.broken, 2);
    assert_eq!(fr.rallied, 1);
    assert!(fr.shaken >= 2, "{}", fr.shaken);
    assert_eq!(fr.survivors, rec.fit + rec.broken);
    assert_eq!(fr.shaken, rec.fit_shaken);
    assert_eq!(fr.walking_wounded, 2, "17 and 19, whatever their nerve");
    // Fit, shaken, broken, and the men out of the fight: every man once.
    let fit = fr.survivors - fr.broken - fr.shaken;
    let parts = fit + fr.shaken + fr.broken + fr.wia + fr.kia + fr.surrendered + fr.fled;
    assert_eq!(parts, rec.started);
    assert_eq!(fr.casualties, fr.kia + fr.wia + fr.surrendered);
}

/// Steps with soldier 12's morale held at `morale` until his band is `until` or it is not
/// (`reached`), at most a minute.
fn hold_morale_until(b: &mut Battle, morale: f64, reached: impl Fn(Band) -> bool) {
    for _ in 0..1200 {
        edit(b, 12, |u| {
            let m = u.morale.as_mut().unwrap();
            (m.morale, m.suppression) = (morale, 0.0);
        });
        b.step();
        if reached(soldier(b, 12).morale.as_ref().unwrap().band) {
            return;
        }
    }
    panic!("soldier 12 never got there");
}

#[test]
fn a_man_who_breaks_and_rallies_twice_counts_once_in_each() {
    let mut b = Battle::new(platoon()).unwrap();
    for _ in 0..2 {
        hold_morale_until(&mut b, 5.0, |band| band == Band::Broken);
        hold_morale_until(&mut b, 90.0, |band| band != Band::Broken);
    }
    finish(&mut b);
    let fr = side(b.result().unwrap(), FR);
    assert_eq!((fr.broke_during, fr.rallied_during), (1, 1));
    assert_eq!(fr.broken, 0, "he is no longer broken");
}

/// A French soldier `distance` metres inside `edge` of a 100 m square, `along` it.
fn by(edge: crate::morale::Edge, distance: f64, along: f64) -> Point {
    use crate::morale::Edge::*;
    match edge {
        MinX => pt(distance, along),
        MaxX => pt(100.0 - distance, along),
        MinY => pt(along, distance),
        MaxY => pt(along, 100.0 - distance),
    }
}

#[test]
fn a_broken_man_at_his_edge_when_the_battle_ends_has_fled_whichever_edge_it_is() {
    use crate::morale::Edge::*;
    for edge in [MinX, MaxX, MinY, MaxY] {
        // 1 at the edge, 2 exactly on the threshold, 3 just short, 4 dead there, 5 a prisoner there,
        // 6 steady; the German across the map.
        let distances = [0.6, 1.0, 1.2, 0.5, 0.5, 10.0];
        let man = |(i, d): (usize, &f64)| {
            let id = i as u32 + 1;
            hold_soldier(
                id,
                FR,
                "fr-infantry-1914",
                by(edge, *d, 40.5 + 3.0 * id as f64),
                None,
            )
        };
        let mut units: Vec<_> = distances.iter().enumerate().map(man).collect();
        let far = by(edge, 95.0, 50.5);
        units.push(hold_soldier(GERMAN, DE, "de-infantry-1914", far, None));
        let mut b = Battle::new(scenario(ArenaMap::flat(100, 100), units)).unwrap();
        for id in 1..=5 {
            edit(&mut b, id, |u| band(u, Band::Broken, 5.0));
        }
        edit(&mut b, 4, kill);
        edit(&mut b, 5, |u| u.morale.as_mut().unwrap().surrendered = true);
        let fr = side(&b.stop(), FR);
        assert_eq!(
            (fr.fled, fr.broken, fr.kia, fr.surrendered, fr.survivors),
            (2, 1, 1, 1, 2),
            "{edge:?}"
        );
        for id in [1, 2] {
            assert_eq!(soldier(&b, id).combat.behavior, Behavior::Fled, "{edge:?}");
        }
        assert_ne!(soldier(&b, 3).combat.behavior, Behavior::Fled, "{edge:?}");
    }
}

/// The platoon with soldier 16 broken 4 m from the west edge, the side he runs to, and 17 broken
/// too far off to make it; the battle ends at `limit` seconds if given.
fn running_for_the_edge(limit: Option<f64>) -> Battle {
    let mut s = platoon();
    s.time_limit = limit;
    for u in s.units.iter_mut().filter(|u| u.id == 16) {
        u.position.x = 4.0;
    }
    let mut b = Battle::new(s).unwrap();
    for id in [16, 17] {
        edit(&mut b, id, |u| band(u, Band::Broken, 5.0));
    }
    b
}

/// Steps soldier 16's morale held broken.
fn step_broken(b: &mut Battle) {
    for id in [16, 17] {
        edit(b, id, |u| band(u, Band::Broken, 5.0));
    }
    b.step();
}

#[test]
fn a_broken_man_who_crosses_the_threshold_on_the_last_tick_has_fled() {
    // Where he crosses: more than a metre off before a tick's move, within it after.
    let mut probe = running_for_the_edge(None);
    let crossing = (0..400).find_map(|_| {
        let before = soldier(&probe, 16).nav.position.x;
        step_broken(&mut probe);
        let after = soldier(&probe, 16).nav.position.x;
        (before > 1.0 && after <= 1.0).then_some(probe.tick)
    });
    let last = crossing.expect("he never crossed within a metre of the edge");
    assert!(
        !soldier(&probe, 16).is_fled(),
        "the latch has not seen him yet"
    );

    // The same battle, ending on that tick.
    let mut b = running_for_the_edge(Some(f64::from(last) * crate::definitions::STEP));
    while !b.is_finished() {
        step_broken(&mut b);
    }
    assert_eq!(b.tick, last);
    let result = b.result().unwrap().clone();
    assert_eq!(result.reason, ResultReason::Timeout);
    let fr = side(&result, FR);
    assert_eq!((fr.fled, fr.broken), (1, 1));
    assert_eq!(soldier(&b, 16).combat.behavior, Behavior::Fled);
    let record = b.engagement_record().unwrap();
    assert_eq!(record.man(16).unwrap().fate, Fate::Fled);
    assert_eq!(record.man(17).unwrap().fate, Fate::Broken);
}

/// Every Frenchman of `b` Shaken after breaking and rallying.
fn all_rallied(b: &mut Battle) {
    let french: Vec<u32> = (b.units.iter())
        .filter(|u| u.placement.faction == FR && u.can_act())
        .map(|u| u.placement.id)
        .collect();
    for id in french {
        edit(b, id, |u| {
            band(u, Band::Shaken, 45.0);
            u.morale.as_mut().unwrap().rallied = Some(Rallied {
                tick: 0,
                share_fallen: 0.2,
            });
        });
    }
}

/// A side of rallied men loses by rout with all of them still on the field, and says so (#324).
fn beaten_with_everyone_left(mut b: Battle) {
    all_rallied(&mut b);
    let able = (b.units.iter())
        .filter(|u| u.placement.faction == FR && u.can_act())
        .count() as u32;
    b.step();
    let result = b.result().expect("over at once").clone();
    assert_eq!(
        (result.reason, result.winner),
        (ResultReason::Rout, Some(DE))
    );
    let fr = side(&result, FR);
    assert_eq!((fr.survivors, fr.broken), (able, 0));
    assert_eq!((fr.shaken, fr.rallied), (able, able));
}

#[test]
fn a_side_of_rallied_men_is_routed_with_them_all_shaken_in_its_result() {
    beaten_with_everyone_left(Battle::new(platoon()).unwrap());
}

#[test]
fn the_second_of_linked_battles_counts_only_what_happened_in_it() {
    let mut first = Battle::new(platoon()).unwrap();
    hold_morale_until(&mut first, 5.0, |band| band == Band::Broken);
    hold_morale_until(&mut first, 90.0, |band| band != Band::Broken);
    finish(&mut first);
    let fr = side(first.result().unwrap(), FR);
    assert_eq!((fr.broke_during, fr.rallied_during), (1, 1));

    let mut next = resumed(&first, second());
    next.step();
    let fr = side(&next.stop(), FR);
    assert_eq!(
        (fr.broke_during, fr.rallied_during),
        (0, 0),
        "battle one is not counted"
    );
    // And a beaten side is explained in the second battle as in the first.
    beaten_with_everyone_left(resumed(&first, second()));
}
