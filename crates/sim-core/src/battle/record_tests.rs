//! The record of a finished battle accounts for every man, round and dressing once, as they stood
//! when it ended (#237).

use super::*;
use crate::{
    battle::platoon_scene::*,
    definitions::ww1::{ITEM_8MM_LEBEL, ITEM_FIELD_DRESSING},
    morale::{Edge, Rallied},
    test_builders::{hold_soldier, scenario},
};

fn squad(r: &EngagementRecord, id: u32) -> SquadTally {
    let mut found = r.squads().iter().filter(|s| s.group == Some(id));
    let squad = *found.next().expect("squad in the record");
    assert!(found.next().is_none(), "squad {id} is listed twice");
    squad
}

fn man(r: &EngagementRecord, id: u32) -> &SoldierRecord {
    let mut found = r.soldiers.iter().filter(|s| s.placement.id == id);
    let man = found.next().expect("man in the record");
    assert!(found.next().is_none(), "man {id} is listed twice");
    man
}

#[test]
fn every_man_who_started_has_one_fate() {
    let mut b = finished(platoon());
    edit(&mut b, 11, kill);
    edit(&mut b, 12, |u| injure(u, InjuryState::Incapacitated));
    // He ran, and died of his wound; he is one of the dead only.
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
    edit(&mut b, 17, |u| {
        injure(u, InjuryState::LightlyWounded);
        band(u, Band::Shaken, 45.0);
        u.morale.as_mut().unwrap().rallied = Some(Rallied {
            tick: 900,
            share_fallen: 0.2,
        });
    });
    edit(&mut b, 18, |u| band(u, Band::Wary, 65.0));
    // A wound does not make a broken man available.
    edit(&mut b, 19, |u| {
        injure(u, InjuryState::LightlyWounded);
        band(u, Band::Broken, 5.0);
    });
    for id in 31..=45 {
        edit(&mut b, id, kill);
    }
    let r = b.engagement_record().unwrap();

    assert_eq!(
        squad(&r, FIRST),
        SquadTally {
            faction: FR,
            group: Some(FIRST),
            leader: Some(16),
            started: 15,
            fit: 8,
            fit_wounded: 1,
            fit_wary: 1,
            fit_shaken: 1,
            broken: 2,
            killed: 2,
            incapacitated: 1,
            fell_broken: 0,
            fled: 1,
            surrendered: 1,
        }
    );
    let gone = squad(&r, SECOND);
    assert_eq!((gone.started, gone.fallen(), gone.fit), (15, 15, 0));
    assert_eq!(gone.leader, None);

    let shaken = man(&r, 17);
    assert_eq!(shaken.fate, Fate::Fit);
    assert_eq!(shaken.morale.unwrap().rallied_at_share, Some(0.2));
    assert_eq!(man(&r, 18).morale.unwrap().rallied_at_share, None);

    let ids: Vec<u32> = r.soldiers.iter().map(|s| s.placement.id).collect();
    let started: Vec<u32> = b.scenario.units.iter().map(|u| u.id).collect();
    assert_eq!(ids.len(), started.len());
    assert!(started.iter().all(|id| ids.contains(id)));
    let last = |f| r.squads().iter().rfind(|s| s.faction == f).unwrap();
    assert_eq!((last(FR).group, last(FR).started), (None, 1), "man 60");
    for s in r.squads() {
        let fates = s.fit + s.broken + s.fallen() + s.fled + s.surrendered;
        assert_eq!(fates, s.started, "{s:?}");
    }
    assert_eq!(
        r.squads().iter().map(|s| s.started).sum::<u32>() as usize,
        started.len()
    );
}

/// Nine of a squad of 15 fall and two more run or give up, and the record says nine, as the wear on
/// the squad's morale does. A tenth who falls on the last tick, after morale has looked, counts too.
#[test]
fn a_squads_losses_are_its_dead_and_incapacitated_of_the_men_it_started_with() {
    let mut b = Battle::new(platoon()).expect("valid scenario");
    for id in 11..=16 {
        edit(&mut b, id, kill);
    }
    for id in 17..=19 {
        edit(&mut b, id, |u| injure(u, InjuryState::Incapacitated));
    }
    edit(&mut b, 20, |u| u.morale.as_mut().unwrap().fled = true);
    edit(&mut b, 21, |u| {
        u.morale.as_mut().unwrap().surrendered = true
    });
    finish(&mut b);

    let first = squad(&b.engagement_record().unwrap(), FIRST);
    assert_eq!((first.fallen(), first.started), (9, 15));
    let share = f64::from(first.fallen()) / f64::from(first.started);
    assert_eq!(share, b.morale.share_fallen_for_test(FIRST));

    edit(&mut b, 22, kill);
    assert_eq!(squad(&b.engagement_record().unwrap(), FIRST).fallen(), 10);
}

/// Four men run and two of them are shot, one after he has rallied: only he and the man who fell at
/// his post wear the squad down, in this battle and as it goes into the next.
#[test]
fn men_who_fall_after_they_broke_do_not_wear_their_squad_down() {
    let mut b = Battle::new(platoon()).expect("valid scenario");
    for id in 11..=14 {
        edit(&mut b, id, |u| band(u, Band::Broken, 10.0));
    }
    edit(&mut b, 12, |u| band(u, Band::Shaken, 40.0));
    for id in [11, 12, 20] {
        edit(&mut b, id, kill);
    }
    finish(&mut b);

    let first = squad(&b.engagement_record().unwrap(), FIRST);
    assert_eq!((first.killed, first.fell_broken, first.fallen()), (3, 1, 2));
    assert_eq!(b.morale.share_fallen_for_test(FIRST), 2.0 / 15.0);
    let next = resumed(&b, second());
    let carried = next.morale.share_fallen_for_test(FIRST);
    assert!((carried - 1.0 / 15.0).abs() < 1e-12, "{carried}");
}

/// Two lines fire at each other across open ground, and time runs out while a Frenchman reloads.
/// The record has him, and a man caught bandaging himself, finish the work.
#[test]
fn every_round_and_dressing_is_fired_used_or_still_carried() {
    let line = |first: u32, side: u32, def: &'static str, x: f64| {
        (0..8).map(move |i| {
            let at = pt(x, 10.5 + 3.0 * f64::from(i));
            hold_soldier(first + i, side, def, at, None)
        })
    };
    let units: Vec<UnitPlacement> = line(1, FR, "fr-infantry-1914", 10.5)
        .chain(line(21, DE, "de-infantry-1914", 90.5))
        .collect();
    let mut b = Battle::new(Scenario {
        time_limit: Some(300.0),
        ..scenario(ArenaMap::flat(110, 45), units)
    })
    .expect("valid scenario");
    // One round in each rifle, so that they must soon reload: 112 loose and 1 loaded.
    for id in 1..=8 {
        edit(&mut b, id, |u| u.combat.weapons[0].loaded = 1);
    }
    let caught = |b: &Battle, u: &Unit| {
        u.is_combat_effective() && u.combat.weapons[0].reload_until > b.tick + 1
    };
    let reloading = |b: &Battle| {
        let mut own = b.units.iter().filter(|u| u.placement.faction == FR);
        own.any(|u| caught(b, u))
    };
    while !reloading(&b) {
        b.step();
        assert!(!b.is_finished(), "nobody had to reload");
    }
    b.scenario.time_limit = Some(b.elapsed());
    b.step();
    assert!(b.is_finished() && reloading(&b));
    // The first man is caught bandaging himself.
    let now = b.tick;
    edit(&mut b, 1, |u| {
        crate::wounds::dressing::begin(u, ITEM_FIELD_DRESSING, None, now);
    });
    assert!(b.units[0].combat.dressing.is_some());

    let r = b.engagement_record().unwrap();
    let mut reloaded = 0;
    for u in b.units.iter().filter(|u| u.placement.faction == FR) {
        let s = man(&r, u.placement.id);
        let loaded: u32 = s.weapons.iter().map(|w| w.loaded).sum();
        let loose = s.inventory.count_item(ITEM_8MM_LEBEL);
        let id = s.placement.id;
        assert_eq!(loaded + loose + u.combat.shots, 113, "man {id}");
        let held = s.inventory.held_weapon_entry().map(|(id, _)| id);
        assert!(s.weapons.iter().any(|w| Some(w.entry_id) == held));
        assert!(s.sustainment.hydration < 100.0, "man {id} is as he started");
        if caught(&b, u) {
            assert_eq!(loaded, 8, "man {id} was reloading");
            reloaded += 1;
        } else {
            assert_eq!(loaded, u.combat.weapons[0].loaded, "man {id} was not");
        }
    }
    assert!(reloaded > 0, "nobody was caught reloading");
    assert_eq!(man(&r, 1).inventory.count_item(ITEM_FIELD_DRESSING), 0);
    assert!(
        b.units[0].combat.dressing.is_some(),
        "the battle is left alone"
    );
}

#[test]
fn a_bayonet_half_fixed_is_not_on_the_rifle() {
    let mut b = finished(platoon());
    let now = b.tick;
    for (id, ready) in [(11, now), (12, now + 1)] {
        edit(&mut b, id, |u| {
            let bayonet = crate::definitions::ww1::ITEM_LEBEL_BAYONET;
            u.combat.weapons[0].bayonet = Some(bayonet);
            u.combat.weapons[0].bayonet_ready = ready;
        });
    }
    let r = b.engagement_record().unwrap();
    assert!(man(&r, 11).weapons[0].bayonet.is_some());
    assert!(man(&r, 12).weapons[0].bayonet.is_none());
}

/// The lieutenant falls on the last tick, too late for the battle to hand over command. His
/// wounded orderly leads, one tier less experienced, unless he has a tier of his own.
#[test]
fn a_commander_lost_on_the_last_tick_has_been_succeeded() {
    use OfficerExperience::{Green, Master, Veteran};
    let s = |own: Option<OfficerExperience>| {
        let mut s = platoon();
        s.officer_mode = Some(OfficerModeConfig {
            player_faction: FR,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        });
        s.units[0].officer_experience = Some(Veteran);
        s.units[1].officer_experience = own;
        finished(s)
    };
    let commander = |b: &Battle| b.engagement_record().unwrap().commander;
    for (own, tier) in [(None, OfficerExperience::Regular), (Some(Master), Master)] {
        let mut b = s(own);
        assert_eq!(commander(&b), Some((1, Veteran)));
        edit(&mut b, 1, kill);
        edit(&mut b, 2, |u| injure(u, InjuryState::LightlyWounded));
        assert_eq!(commander(&b), Some((2, tier)));
        assert_eq!(b.active_commander_id(), Some(1), "the battle is left alone");
    }
    let mut b = s(Some(Green));
    for u in b.units.iter_mut().filter(|u| u.placement.faction == FR) {
        kill(u);
    }
    assert_eq!(commander(&b), None);
    assert_eq!(commander(&finished(platoon())), None, "no Officer Mode");
}

#[test]
fn only_a_battle_fought_to_its_end_leaves_a_record() {
    let mut b = Battle::new(platoon()).expect("valid scenario");
    b.step();
    assert_eq!(b.engagement_record().unwrap_err(), RecordRefusal::Running);
    b.stop();
    assert_eq!(b.engagement_record().unwrap_err(), RecordRefusal::Stopped);
}

#[test]
fn reading_the_record_twice_gives_the_same_and_leaves_the_battle_alone() {
    let b = finished(platoon());
    let rng = b.rng;
    let r = b.engagement_record().unwrap();
    assert_eq!(
        format!("{r:?}"),
        format!("{:?}", b.engagement_record().unwrap())
    );
    assert_eq!(b.rng, rng);
    assert_eq!(Some(r.result()), b.result());
    // The French start in the west of the map, the German in the east.
    let edges = [FR, DE].map(|side| b.morale.retreat_edge(side));
    assert_eq!(edges, [Edge::MinX, Edge::MaxX]);
}
