//! Thresholded casualty shock (ADR 0014 §4 amendment) with the 1914 French infantry spec: a
//! few losses in a full line cost little, a second tenth within seconds surges, losses spread
//! over time stay light, and sight notice stops at `casualty_notice_radius`.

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
fn a_second_tenth_lost_within_seconds_surges_and_breaks_the_line() {
    let mut battle = line(20);
    let first = loss_after_kill(&mut battle, &[10, 11], 5);
    run(&mut battle, 18);
    let second = loss_after_kill(&mut battle, &[12, 13], 5);
    assert!(first < 10.0, "the first tenth is absorbed, lost {first}");
    assert!(
        second > 5.0 * first,
        "the second tenth surges: {first} then {second}"
    );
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
