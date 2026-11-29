//! Routing search bounds (ADR 0016 §7 amendment): a routing soldier weighs only its nearest
//! remembered threats (option E), and protected routing searches are rationed per tick, with
//! waiting soldiers running straight back meanwhile (option I).

use super::*;
use crate::{
    definitions::{ROUTING_SEARCHES_PER_TICK, ROUTING_THREAT_LIMIT},
    morale::routing_threats,
};

#[test]
fn routing_weighs_only_the_nearest_remembered_threats_in_distance_order() {
    let mut u = Unit::new(soldier(1, 0, "fr-infantry-1914", pt(10.5, 10.5), None));
    let def = crate::definitions::default_unit_spec();
    // Six remembered enemies, IDs deliberately out of distance order.
    let distances = [90.0, 30.0, 150.0, 60.0, 20.0, 120.0];
    let contacts: Vec<_> = distances
        .iter()
        .enumerate()
        .map(|(k, d)| (100 + k as u32, 1, pt(10.5 + d, 10.5), def))
        .collect();
    u.perception.update_observations(1, &contacts);
    let mut buf = Vec::new();
    routing_threats(&u, &mut buf);
    let got: Vec<f64> = buf
        .iter()
        .map(|t| t.position.distance(u.nav.position))
        .collect();
    assert_eq!(ROUTING_THREAT_LIMIT, 4);
    assert_eq!(got, vec![20.0, 30.0, 60.0, 90.0]);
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
