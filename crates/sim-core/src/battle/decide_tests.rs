//! Unit tests for the wide investigation-search budget: one search per tick, and
//! deferred soldiers take turns round-robin.

use super::*;
use crate::definitions::catalog;

fn squad(n: u32) -> Vec<Unit> {
    (0..n)
        .map(|id| {
            Unit::new(UnitPlacement {
                id,
                faction: 0,
                definition_id: "infantry".into(),
                position: Point {
                    x: 2.5 + id as f64,
                    y: 2.5,
                },
                doctrine: catalog().default_doctrine.into(),
                group: None,
                loadout: None,
                ..Default::default()
            })
        })
        .collect()
}

/// Every soldier who wants a wide search this tick asks in unit-index order; returns who ran one.
fn tick(budget: &mut InvestigationBudget, units: &[Unit], wanting: &[usize]) -> Vec<usize> {
    budget.start_tick(units);
    let mut ran = Vec::new();
    for &i in wanting {
        let search = if budget.allows(i) {
            ran.push(i);
            InvestigationSearch::Ran
        } else {
            InvestigationSearch::Deferred
        };
        budget.record(i, search);
    }
    ran
}

#[test]
fn only_one_wide_search_runs_per_tick() {
    assert_eq!(INVESTIGATION_SEARCHES_PER_TICK, 1);
    let units = squad(4);
    let mut budget = InvestigationBudget::default();
    assert_eq!(tick(&mut budget, &units, &[0, 1, 2, 3]), [0]);
    assert_eq!(budget.waiting, [false, true, true, true]);
    // Next tick the first waiting soldier holds the turn, so he decides even if not due.
    budget.start_tick(&units);
    assert!(budget.is_turn(1));
    assert!(!budget.is_turn(2) && !budget.is_turn(3));
}

#[test]
fn deferred_soldiers_are_served_round_robin_before_newcomers() {
    let units = squad(4);
    let mut budget = InvestigationBudget::default();
    assert_eq!(tick(&mut budget, &units, &[0, 1, 2, 3]), [0]);
    // Soldier 0 asks again at once, but 1, 2 and 3 were deferred first and go in turn.
    assert_eq!(tick(&mut budget, &units, &[0, 1, 2, 3]), [1]);
    assert_eq!(tick(&mut budget, &units, &[0, 2, 3]), [2]);
    assert_eq!(tick(&mut budget, &units, &[0, 3]), [3]);
    // The cursor wraps: soldier 0, deferred since tick two, is served next.
    assert_eq!(tick(&mut budget, &units, &[0]), [0]);
}

#[test]
fn a_waiting_soldier_who_can_no_longer_act_loses_his_turn() {
    let mut units = squad(3);
    let mut budget = InvestigationBudget::default();
    assert_eq!(tick(&mut budget, &units, &[0, 1, 2]), [0]);
    units[1].vitals.hp = 0.0;
    assert_eq!(tick(&mut budget, &units, &[2]), [2]);
}

#[test]
fn a_waiting_soldier_who_breaks_gives_up_his_turn() {
    let mut units = squad(3);
    let mut budget = InvestigationBudget::default();
    assert_eq!(tick(&mut budget, &units, &[0, 1]), [0]);
    assert_eq!(budget.waiting, [false, true, false]);
    units[1].morale.as_mut().expect("infantry has morale").band = crate::morale::Band::Broken;
    // He routs instead of deciding, so another soldier searches on this tick.
    budget.start_tick(&units);
    assert_eq!(budget.turn, None);
    assert!(budget.allows(2));
    assert_eq!(budget.waiting, [false; 3]);
}

#[test]
fn an_unused_turn_frees_the_budget_for_later_soldiers() {
    let units = squad(3);
    let mut budget = InvestigationBudget::default();
    assert_eq!(tick(&mut budget, &units, &[0, 1]), [0]);
    // Soldier 1 holds the turn but no longer needs a search; soldier 2, after him, may search.
    budget.start_tick(&units);
    assert_eq!(budget.turn, Some(1));
    assert!(
        !budget.allows(2),
        "nobody else searches before the turn holder decides"
    );
    budget.record(1, InvestigationSearch::NotNeeded);
    assert!(budget.allows(2));
}
