//! Shot telemetry in `FactionResult`: each hit counted once from the impact
//! log, before it is trimmed; only shots counted; friendly fire apart; totals matching a battle.
//! Also when a side left with rallied or shaken men is beaten (ADR 0014).

use super::*;
use crate::{
    battle::{Battle, MAX_RECENT_IMPACTS},
    test_builders,
};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Soldier 1 of France (faction 0) and soldier 2 of Germany (faction 1).
fn two_sides() -> (Scenario, Vec<Unit>) {
    let placements = vec![
        test_builders::soldier(1, 0, "test-instant-infantry", pt(10.5, 10.5)),
        test_builders::soldier(2, 1, "test-instant-infantry", pt(30.5, 10.5)),
    ];
    let units = placements.iter().cloned().map(Unit::new).collect();
    let scenario = test_builders::scenario(ArenaMap::flat(40, 20), placements);
    (scenario, units)
}

fn event(
    tick: u32,
    shooter_id: u32,
    source: ImpactSource,
    hit: Option<u32>,
    ff: bool,
) -> ImpactEvent {
    ImpactEvent {
        tick,
        shooter_id,
        source,
        origin: None,
        impact: pt(20.0, 10.5),
        kind: if hit.is_some() {
            ImpactKind::Soldier
        } else {
            ImpactKind::Ground
        },
        hit_unit_id: hit,
        friendly_fire: ff,
        blast_radius: None,
        friendly_blast_victims: Vec::new(),
    }
}

#[test]
fn a_hit_is_counted_once_although_it_stays_in_the_log_for_several_ticks() {
    let (scenario, units) = two_sides();
    let mut tally = vec![ShotTally::default(); 2];
    let log = vec![event(5, 1, ImpactSource::Shot, Some(2), false)];
    for tick in 5..11 {
        tally_shots(&mut tally, &scenario, &units, &log, tick);
    }
    assert_eq!(tally[0].hits_landed, 1);
    assert_eq!(tally[1], ShotTally::default());
}

#[test]
fn a_tick_with_more_events_than_the_log_keeps_still_counts_every_hit() {
    let (scenario, units) = two_sides();
    let mut tally = vec![ShotTally::default(); 2];
    let mut log = vec![event(4, 1, ImpactSource::Shot, Some(2), false)];
    let busy = MAX_RECENT_IMPACTS + 44;
    log.extend((0..busy).map(|_| event(5, 2, ImpactSource::Shot, Some(1), false)));
    tally_shots(&mut tally, &scenario, &units, &log, 5);
    assert_eq!(tally[1].hits_landed, busy as u32);
    assert_eq!(
        tally[0].hits_landed, 0,
        "last tick's hit is not counted again"
    );
}

#[test]
fn bayonet_strikes_blasts_and_near_misses_are_not_shot_hits() {
    let (scenario, units) = two_sides();
    let mut tally = vec![ShotTally::default(); 2];
    let log = vec![
        event(7, 1, ImpactSource::Melee, Some(2), false),
        event(7, 1, ImpactSource::Blast, Some(2), false),
        event(7, 1, ImpactSource::Shot, None, false),
        event(7, 1, ImpactSource::Shot, None, true),
    ];
    tally_shots(&mut tally, &scenario, &units, &log, 7);
    assert_eq!(tally, vec![ShotTally::default(); 2]);
}

#[test]
fn a_friendly_fire_hit_counts_only_as_friendly_fire() {
    let (scenario, units) = two_sides();
    let mut tally = vec![ShotTally::default(); 2];
    let log = vec![event(3, 2, ImpactSource::Shot, Some(1), true)];
    tally_shots(&mut tally, &scenario, &units, &log, 3);
    assert_eq!(
        tally[1],
        ShotTally {
            hits_landed: 0,
            friendly_fire_hits: 1
        }
    );
}

#[test]
fn battle_results_report_the_rounds_fired_and_the_hits_seen_in_the_impact_stream() {
    let (scenario, _) = two_sides();
    let mut battle = Battle::new(scenario).expect("valid battle");
    let mut hits = [0u32; 2];
    while battle.result().is_none() && battle.tick() < 2_000 {
        let before = battle.tick();
        battle.step();
        for e in battle.impacts_since(before) {
            if e.source == ImpactSource::Shot && e.hit_unit_id.is_some() && !e.friendly_fire {
                hits[if e.shooter_id == 1 { 0 } else { 1 }] += 1;
            }
        }
    }
    let shots: Vec<u32> = [1, 2]
        .iter()
        .map(|id| {
            let s = battle.snapshot();
            s.units.iter().find(|u| u.id == *id).unwrap().shots_fired
        })
        .collect();
    let result = battle.stop();
    assert!(hits.iter().sum::<u32>() > 0, "the duel landed hits");
    for (side, entry) in result.factions.iter().enumerate() {
        assert_eq!(entry.shots_fired, shots[side], "side {side} rounds");
        assert_eq!(entry.hits_landed, hits[side], "side {side} hits");
        assert_eq!(entry.friendly_fire_hits, 0);
        assert!(entry.hits_landed <= entry.shots_fired);
    }
}

/// How a battle between `french` men, `rallied` of them rallied and still Shaken and `running`
/// Broken, and as many Germans, `german_rallied` of them rallied, stands: `None` if it goes on.
fn standing(
    french: u32,
    rallied: u32,
    running: u32,
    german_rallied: u32,
    commanded: Option<u32>,
) -> Option<(ResultReason, Option<u32>)> {
    standing_beside_a_lost_gun(french, rallied, running, german_rallied, commanded, 0..0)
}

/// The same, when the Frenchmen `gunners` serve a gun that will not fire again.
fn standing_beside_a_lost_gun(
    french: u32,
    rallied: u32,
    running: u32,
    german_rallied: u32,
    commanded: Option<u32>,
    gunners: std::ops::Range<u32>,
) -> Option<(ResultReason, Option<u32>)> {
    use crate::morale::{Band, Rallied};
    let mut placements = vec![];
    for (faction, x) in [(0, 10.5), (1, 60.5)] {
        placements.extend((0..french).map(|k| {
            let def = ["fr-infantry-1914", "de-infantry-1914"][faction as usize];
            let at = pt(x, 1.5 + f64::from(k));
            test_builders::soldier(1 + faction * 100 + k, faction, def, at)
        }));
    }
    let mut units: Vec<Unit> = placements.iter().cloned().map(Unit::new).collect();
    let scenario = test_builders::scenario(ArenaMap::flat(80, 80), placements);
    let objectives = ObjectiveSystem::new(&scenario);
    for u in &mut units {
        let (faction, k) = (u.placement.faction, (u.placement.id - 1) % 100);
        let came_back = if faction == 0 {
            rallied
        } else {
            german_rallied
        };
        let m = u.morale.as_mut().unwrap();
        if k < came_back {
            m.band = Band::Shaken;
            m.rallied = Some(Rallied {
                tick: 0,
                share_fallen: 0.0,
            });
        } else if faction == 0 && k < rallied + running {
            m.band = Band::Broken;
        }
    }
    let tally = [ShotTally::default(); 2];
    let circumstances = Circumstances {
        stalemate: false,
        commanded,
        gun_lost: &|i| units[i].placement.faction == 0 && gunners.contains(&(i as u32)),
    };
    evaluate(&scenario, &units, &objectives, &tally, 1, &circumstances)
        .map(|r| (r.reason, r.winner))
}

#[test]
fn a_side_left_with_rallied_men_and_hardly_anyone_else_is_beaten() {
    let routed = Some((ResultReason::Rout, Some(1)));
    assert_eq!(standing(40, 6, 34, 0, None), routed, "rallied men alone");
    assert_eq!(standing(40, 6, 32, 0, None), routed, "and two others");
    assert_eq!(standing(40, 6, 31, 0, None), None, "three others hold on");
}

#[test]
fn a_side_that_never_rallied_or_is_small_is_not_beaten_early() {
    assert_eq!(standing(40, 0, 39, 0, None), None, "one man who never ran");
    assert_eq!(standing(4, 1, 2, 0, None), None, "one of four still stands");
}

#[test]
fn the_crew_of_a_lost_gun_does_not_keep_a_beaten_side_in_the_battle() {
    let routed = Some((ResultReason::Rout, Some(1)));
    let left = |running, gunners| standing_beside_a_lost_gun(40, 6, running, 0, None, gunners);
    assert_eq!(left(29, 0..0), None, "five others hold on");
    assert_eq!(left(29, 35..40), routed, "but not beside a lost gun");
    assert_eq!(left(26, 35..40), None, "three riflemen besides them do");
    assert_eq!(
        standing_beside_a_lost_gun(40, 0, 35, 0, None, 35..40),
        None,
        "a crew alone, with nobody shaken, is no beaten side"
    );
}

#[test]
fn two_beaten_sides_fight_on_and_so_does_the_players_officer() {
    assert_eq!(standing(40, 6, 34, 40, None), None, "both beaten");
    assert_eq!(standing(40, 6, 34, 0, Some(0)), None, "the player's side");
    let routed = Some((ResultReason::Rout, Some(1)));
    assert_eq!(
        standing(40, 6, 34, 0, Some(1)),
        routed,
        "the player's enemy"
    );
}

/// Who has won at `tick` with forty Frenchmen of whom ten Shaken ones who never broke and `steady`
/// others still fight, after `spoil` has had its way with the first of them.
fn shaken_but_never_broken(steady: usize, tick: u32, spoil: impl Fn(&mut Unit)) -> Option<u32> {
    use crate::morale::Band;
    let placements: Vec<UnitPlacement> = (0..41)
        .map(|k| {
            let (faction, x) = if k < 40 { (0, 10.5) } else { (1, 60.5) };
            let def = ["fr-infantry-1914", "de-infantry-1914"][faction as usize];
            test_builders::soldier(k + 1, faction, def, pt(x, 1.5 + f64::from(k)))
        })
        .collect();
    let mut units: Vec<Unit> = placements.iter().cloned().map(Unit::new).collect();
    let scenario = test_builders::scenario(ArenaMap::flat(80, 80), placements);
    for (k, u) in units[..40].iter_mut().enumerate() {
        u.perception.last_contact = 100;
        u.morale.as_mut().unwrap().band = match k {
            0..10 => Band::Shaken,
            k if k < 10 + steady => Band::Steady,
            _ => Band::Broken,
        };
    }
    spoil(&mut units[0]);
    let objectives = ObjectiveSystem::new(&scenario);
    let tally = [ShotTally::default(); 2];
    let circumstances = Circumstances {
        stalemate: false,
        commanded: None,
        gun_lost: &|_| false,
    };
    let result = evaluate(&scenario, &units, &objectives, &tally, tick, &circumstances)?;
    assert_eq!(result.reason, ResultReason::Rout);
    result.winner
}

#[test]
fn a_side_of_shaken_men_left_in_peace_is_beaten_though_nobody_rallied() {
    let peace = 100 + (LEFT_IN_PEACE_SECONDS / crate::definitions::STEP).round() as u32;
    assert_eq!(shaken_but_never_broken(2, peace, |_| ()), Some(1));
    assert_eq!(shaken_but_never_broken(3, peace, |_| ()), None, "others");
    assert_eq!(shaken_but_never_broken(2, peace - 1, |_| ()), None, "early");
    let sees = |u: &mut Unit| u.perception.last_contact = 101;
    assert_eq!(shaken_but_never_broken(2, peace, sees), None, "in contact");
    let shot_at = |u: &mut Unit| u.morale.as_mut().unwrap().suppression = 5.0;
    assert_eq!(shaken_but_never_broken(2, peace, shot_at), None, "shot at");
    let bereaved = |u: &mut Unit| u.morale.as_mut().unwrap().last_loss_tick = 101;
    assert_eq!(shaken_but_never_broken(2, peace, bereaved), None, "a loss");
}
