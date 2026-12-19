//! Thresholded casualty shock (ADR 0014 §4 amendment) with the 1914 French infantry spec: a
//! few losses in a full line cost little, a second fifth within seconds surges, losses spread
//! over time stay light, sight notice stops at `casualty_notice_radius`, and a mass break is
//! spread over the hesitation window.

use super::*;

const FRENCH: &str = "fr-infantry-1914";

/// A leaderless line of `n` French soldiers 2 m apart, plus one German boxed in out of sight.
fn line(n: u32) -> Battle {
    let mut map = ArenaMap::flat(160, 20);
    map.patrol.clear();
    box_around(&mut map, 150, 10);
    let mut units: Vec<UnitPlacement> = (0..n)
        .map(|k| soldier(k + 1, 0, FRENCH, pt(10.5 + 2.0 * k as f64, 10.5), None))
        .collect();
    units.push(soldier(100, 1, "de-infantry-1914", pt(150.5, 10.5), None));
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    battle.step();
    battle
}

fn kill(battle: &mut Battle, ids: &[u32]) {
    for u in battle.units_mut_for_test() {
        if ids.contains(&u.placement.id) {
            u.vitals.hp = 0.0;
        }
    }
}

/// Morale lost by `observer` over the next two ticks after `ids` fall.
fn loss_after_kill(battle: &mut Battle, ids: &[u32], observer: u32) -> f64 {
    let before = morale_of(battle, observer).morale;
    kill(battle, ids);
    battle.step();
    battle.step();
    before - morale_of(battle, observer).morale
}

fn run(battle: &mut Battle, ticks: u32) {
    for _ in 0..ticks {
        battle.step();
    }
}

#[test]
fn one_loss_in_a_full_line_costs_little() {
    let mut battle = line(20);
    let loss = loss_after_kill(&mut battle, &[10], 5);
    assert!(loss > 0.0, "the casualty is noticed");
    assert!(loss < 5.0, "one of twenty costs little, lost {loss}");
    for id in (1..=20).filter(|&id| id != 10) {
        assert_eq!(
            morale_of(&battle, id).kind(),
            MoraleStateKind::Steady,
            "soldier {id} stays steady"
        );
    }
}

#[test]
fn a_second_fifth_lost_within_seconds_shakes_and_two_fifths_more_break_the_line() {
    // Threshold 35%, surge 25: a fifth then another fifth shakes a leaderless line...
    let mut battle = line(20);
    let first = loss_after_kill(&mut battle, &[10, 11, 12, 13], 5);
    run(&mut battle, 18);
    let second = loss_after_kill(&mut battle, &[14, 15, 16, 17], 5);
    assert!(first < 10.0, "the first fifth is absorbed, lost {first}");
    assert!(
        second > first,
        "the second fifth surges: {first} then {second}"
    );
    run(&mut battle, 20);
    assert_ne!(morale_of(&battle, 5).kind(), MoraleStateKind::Broken);
    // ...while a fifth then two fifths within seconds breaks it (after the 1 s hesitation).
    let mut battle = line(20);
    loss_after_kill(&mut battle, &[10, 11, 12, 13], 5);
    run(&mut battle, 18);
    let second = loss_after_kill(&mut battle, &[14, 15, 16, 17, 18, 19, 20, 9], 5);
    assert!(
        second > 5.0 * first,
        "two fifths surge: {first} then {second}"
    );
    run(&mut battle, 20);
    assert_eq!(morale_of(&battle, 5).kind(), MoraleStateKind::Broken);
}

#[test]
fn losses_spread_over_time_stay_light() {
    // Thirty men: each pair stays under a tenth of the shrinking line.
    let mut battle = line(30);
    let first = loss_after_kill(&mut battle, &[10, 11], 5);
    // Twenty seconds: four half-lives of the recent-loss memory.
    run(&mut battle, 400);
    let second = loss_after_kill(&mut battle, &[12, 13], 5);
    assert!(
        second < 2.0 * first,
        "spread losses stay light: {first} then {second}"
    );
    assert_ne!(morale_of(&battle, 5).kind(), MoraleStateKind::Broken);
}

#[test]
fn casualties_beyond_the_notice_radius_are_not_noticed_by_sight() {
    // Observer 1 at x 10.5; friends at 40 m (id 2) and 100 m (id 3) in plain sight.
    let mut map = ArenaMap::flat(160, 20);
    map.patrol.clear();
    box_around(&mut map, 150, 10);
    let units = vec![
        soldier(1, 0, FRENCH, pt(10.5, 10.5), None),
        soldier(2, 0, FRENCH, pt(50.5, 10.5), None),
        soldier(3, 0, FRENCH, pt(110.5, 10.5), None),
        soldier(100, 1, "de-infantry-1914", pt(150.5, 10.5), None),
    ];
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    battle.step();
    assert_eq!(
        loss_after_kill(&mut battle, &[3], 1),
        0.0,
        "100 m: unnoticed"
    );
    assert!(loss_after_kill(&mut battle, &[2], 1) > 0.0, "40 m: noticed");
}

#[test]
fn a_mass_break_spreads_over_the_hesitation_window() {
    let mut battle = line(20);
    kill(&mut battle, &[6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]);
    let survivors: Vec<u32> = (1..=20).filter(|id| !(6..=17).contains(id)).collect();
    let mut broke_at = Vec::new();
    for _ in 0..30 {
        battle.step();
        for &id in &survivors {
            if !broke_at.iter().any(|&(i, _)| i == id)
                && morale_of(&battle, id).kind() == MoraleStateKind::Broken
            {
                broke_at.push((id, battle.tick()));
            }
        }
    }
    assert_eq!(
        broke_at.len(),
        survivors.len(),
        "60% lost at once breaks everyone"
    );
    let ticks: Vec<u32> = broke_at.iter().map(|&(_, t)| t).collect();
    let (first, last) = (*ticks.iter().min().unwrap(), *ticks.iter().max().unwrap());
    let mut distinct = ticks.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert!(
        distinct.len() >= 4,
        "breaks spread over ticks: {broke_at:?}"
    );
    assert!(
        last - first <= 20,
        "all break within one second: {broke_at:?}"
    );
}

#[test]
fn sight_notice_is_limited_to_the_soldiers_own_section() {
    // Observer 1 in section 1 at x 10.5; a section-1 comrade and a section-2 soldier both
    // 40 m away in plain sight (beyond 30 m voice range, within the 50 m notice radius).
    let mut map = ArenaMap::flat(160, 20);
    map.patrol.clear();
    box_around(&mut map, 150, 10);
    let section = |id: u32| GroupDefinition {
        id,
        name: format!("Section {id}"),
        faction: 0,
        parent: None,
        leader: None,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let units = vec![
        soldier(1, 0, FRENCH, pt(10.5, 10.5), Some(1)),
        soldier(2, 0, FRENCH, pt(50.5, 9.5), Some(1)),
        soldier(3, 0, FRENCH, pt(50.5, 11.5), Some(2)),
        soldier(100, 1, "de-infantry-1914", pt(150.5, 10.5), None),
    ];
    let groups = vec![section(1), section(2)];
    let mut battle = Battle::new(scenario(map, 1, groups, units)).unwrap();
    battle.step();
    assert_eq!(
        loss_after_kill(&mut battle, &[3], 1),
        0.0,
        "other section: unnoticed"
    );
    assert!(
        loss_after_kill(&mut battle, &[2], 1) > 0.0,
        "own section: noticed"
    );
}
