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

/// One man of each side; `each` sets what the test changes.
fn duel(map: ArenaMap, at: [Point; 2], each: impl Fn(&mut [UnitPlacement])) -> Battle {
    let mut units: Vec<UnitPlacement> = [(1, 0), (2, 1)]
        .iter()
        .zip(at)
        .map(|(&(id, faction), at)| {
            let kind = ["fr-infantry-1914", "de-infantry-1914"][faction as usize];
            let mut u = crate::test_builders::soldier(id, faction, kind, at);
            u.doctrine.fallback_hp = Some(0.0);
            u
        })
        .collect();
    units[1].doctrine.mission = Some(Mission::Hold);
    units[1].doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
    units[1].doctrine.fire_posture = Some(FirePosture::Standing);
    each(&mut units);
    Battle::new(crate::test_builders::scenario(map, units)).unwrap()
}

#[test]
fn a_man_whose_protected_way_leads_out_of_sight_does_not_turn_back_for_a_look() {
    // The covered way to a firing position runs behind a long wall. He used to step back out to
    // look for the enemy as soon as he lost sight of him, see him, and set out again, for ever.
    let mut map = ArenaMap::flat(260, 140);
    map.obstacles.push(Obstacle {
        x: 40,
        y: 95,
        width: 150,
        height: 1,
        height_metres: 2.0,
    });
    map.patrol = vec![Point { x: 20.5, y: 70.5 }, Point { x: 230.5, y: 70.5 }];
    let at = [Point { x: 20.5, y: 70.5 }, Point { x: 220.5, y: 72.5 }];
    let mut b = duel(map, at, |u| {
        u[0].doctrine.route_preference = Some(RoutePreference::Protected);
        u[0].doctrine.engagement_distance = Some(30.0);
    });
    for _ in 0..(110.0 / crate::definitions::STEP) as usize {
        b.step();
    }
    let x = b.units[0].nav.position.x;
    assert!(x > 80.0, "still at {:?}", b.units[0].nav.position);
}

#[test]
fn grenades_kept_for_an_empty_rifle_are_thrown_before_he_withdraws() {
    let run = |policy: GrenadePolicy| {
        let at = [Point { x: 30.5, y: 10.5 }, Point { x: 35.5, y: 10.5 }];
        let mut b = duel(ArenaMap::flat(60, 20), at, |u| {
            let e = |item_id: &str, quantity: u32| LoadoutEntry {
                item_id: item_id.into(),
                quantity,
            };
            u[0].loadout = Some(UnitLoadout::Inline {
                entries: vec![e("lebel-1886", 1), e("frag-grenade", 2)],
            });
            u[0].doctrine.grenades = Some(GrenadeDoctrine {
                policy,
                ..Default::default()
            });
            u[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
        });
        let mut left_after_throwing = false;
        for _ in 0..(30.0 / crate::definitions::STEP) as usize {
            // The enemy cannot be hurt, so he is there until the last grenade.
            b.units[1].vitals.wounds = None;
            (b.units[1].vitals.hp, b.units[1].vitals.max_hp) = (10_000.0, 10_000.0);
            if let Some(m) = b.units[1].morale.as_mut() {
                (m.morale, m.suppression) = (100.0, 0.0);
            }
            b.step();
            left_after_throwing |= b.units[0].combat.behavior == Behavior::FallingBack;
        }
        (
            b.units[0].inventory.count("frag-grenade"),
            left_after_throwing,
        )
    };
    assert_eq!(run(GrenadePolicy::EmptyRifleOnly), (0, true));
    // Under any other policy he had his chance while he still had rounds.
    assert_eq!(run(GrenadePolicy::Never), (2, true));
}
