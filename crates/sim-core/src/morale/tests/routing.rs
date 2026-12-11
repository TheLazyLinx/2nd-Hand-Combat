//! Routing search bounds (ADR 0016 §7 amendment): a routing soldier weighs only its nearest
//! remembered threat (options E and L), and protected routing searches are rationed per tick, with
//! waiting soldiers running straight back meanwhile (option I).

use super::*;
use crate::{
    definitions::{ROUTING_SEARCHES_PER_TICK, ROUTING_THREAT_LIMIT},
    morale::routing_threats,
};

#[test]
fn routing_weighs_only_the_nearest_remembered_threat() {
    let mut u = Unit::new(soldier(1, 0, "fr-infantry-1914", pt(10.5, 10.5), None));
    let def = crate::unit::Body::upright(crate::definitions::default_unit_spec());
    // Six remembered enemies, IDs deliberately out of distance order.
    let distances = [90.0, 30.0, 150.0, 60.0, 20.0, 120.0];
    let contacts: Vec<_> = distances
        .iter()
        .enumerate()
        .map(|(k, d)| (100 + k as u32, 1, pt(10.5 + d, 10.5), def, 1))
        .collect();
    u.perception.update_observations(1, &contacts);
    let mut buf = Vec::new();
    routing_threats(&u, &mut buf);
    let got: Vec<f64> = buf
        .iter()
        .map(|t| t.position.distance(u.nav.position))
        .collect();
    assert_eq!(ROUTING_THREAT_LIMIT, 1);
    assert_eq!(got, vec![20.0]);
}

#[test]
fn soldiers_breaking_together_get_protected_routes_one_tick_at_a_time() {
    let mut map = ArenaMap::flat(40, 20);
    map.patrol.clear();
    box_around(&mut map, 35, 4);
    // Four soldiers break together; a fifth stays steady so the battle does not end in a rout.
    let mut units: Vec<UnitPlacement> = (1..=5)
        .map(|id| soldier(id, 0, RIFLEMAN, pt(4.5 + 3.0 * id as f64, 15.5), None))
        .collect();
    units.push(soldier(100, 1, RIFLEMAN, pt(35.5, 4.5), None));
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    battle.step();
    for id in 1..=4 {
        with_morale(&mut battle, id, |m| m.morale = 0.0);
    }
    let count = |battle: &Battle| {
        let routing: Vec<&Unit> = battle
            .units_for_test()
            .iter()
            .filter(|u| u.combat.behavior == Behavior::Routing)
            .collect();
        let protected = routing
            .iter()
            .filter(|u| u.nav.route.is_protected())
            .count();
        (routing.len(), protected)
    };
    assert_eq!(ROUTING_SEARCHES_PER_TICK, 1);
    battle.step();
    assert_eq!(count(&battle), (4, 1), "all four run; one protected search");
    for _ in 0..3 {
        battle.step();
    }
    assert_eq!(count(&battle), (4, 4), "one more protected route each tick");
}

#[test]
fn a_1914_retreat_is_planned_in_stages_toward_the_edge() {
    // French at x 100 on a 160 × 200 map: the nearest (retreat) edge is MaxX, 60 m away.
    let mut map = ArenaMap::flat(160, 200);
    map.patrol.clear();
    box_around(&mut map, 20, 100);
    let units = vec![
        soldier(1, 0, "fr-infantry-1914", pt(100.5, 100.5), None),
        soldier(2, 0, "fr-infantry-1914", pt(100.5, 104.5), None),
        soldier(100, 1, "de-infantry-1914", pt(20.5, 100.5), None),
    ];
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    battle.step();
    with_morale(&mut battle, 1, |m| m.morale = 0.0);
    // Past the 1 s break hesitation and the routing search budget.
    for _ in 0..30 {
        battle.step();
    }
    let u = unit_by_id(&battle, 1);
    assert_eq!(u.combat.behavior, Behavior::Routing);
    let goal = u.nav.goal.expect("a retreat stage");
    let from_edge = 160.0 - goal.x;
    assert!(
        (25.0..=31.0).contains(&from_edge),
        "the first stage ends about 30 m nearer the edge, {from_edge:.1} m short of it"
    );
}

#[test]
fn blocked_retreat_edge_respects_per_tick_search_budget_without_false_surrender() {
    // Five soldiers break simultaneously while a wall blocks the direct edge cells straight behind
    // them (so `interim_routing_decision` returns `None`), leaving an open doorway to the side.
    // Every tick must stay within `ROUTING_SEARCHES_PER_TICK`, waiting soldiers must NOT falsely
    // surrender while awaiting their budgeted turn, and every soldier must eventually get a route.
    let mut map = ArenaMap::flat(40, 24);
    map.patrol.clear();
    // Place an obstacle directly on the southern retreat edge (y=23) behind soldiers at x=10..26,
    // leaving open edge at x=2..8 so a protected route around the wall DOES exist.
    map.obstacles.push(Obstacle {
        x: 9,
        y: 23,
        width: 22,
        height: 1,
        height_metres: 2.4,
    });
    // Keep enemy visible within surrender_range to verify waiting soldiers don't falsely surrender.
    let mut units: Vec<UnitPlacement> = (1..=5)
        .map(|id| {
            soldier(
                id,
                0,
                RIFLEMAN,
                pt(10.5 + 3.0 * (id - 1) as f64, 18.5),
                None,
            )
        })
        .collect();
    // Steady ally to prevent rout victory before all 5 are serviced.
    units.push(soldier(6, 0, RIFLEMAN, pt(3.5, 18.5), None));
    // Unarmed enemy well north of the escape edge (not across the southern escape bearing).
    let mut enemy = soldier(100, 1, RIFLEMAN, pt(16.5, 13.5), None);
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    units.push(enemy);

    let mut battle = Battle::new(scenario(map, 7, vec![], units)).unwrap();
    battle.step();
    for id in 1..=5 {
        with_morale(&mut battle, id, |m| {
            m.morale = 0.0;
            m.band = crate::morale::Band::Broken;
        });
    }

    let mut ever_planned = [false; 5];
    for _ in 0..10 {
        battle.step();
        assert!(
            battle.last_step_routing_searches() <= ROUTING_SEARCHES_PER_TICK as usize,
            "tick {} exceeded routing search budget: {} > {}",
            battle.tick(),
            battle.last_step_routing_searches(),
            ROUTING_SEARCHES_PER_TICK
        );
        for id in 1..=5 {
            let u = unit_by_id(&battle, id);
            assert!(
                !u.is_surrendered(),
                "soldier {id} must not surrender while awaiting a budgeted routing search"
            );
            if u.nav.goal.is_some() {
                ever_planned[(id - 1) as usize] = true;
            }
        }
    }
    assert!(
        ever_planned.iter().all(|&p| p),
        "every blocked routing soldier must receive a fair budgeted turn: {ever_planned:?}"
    );
}
