//! Routing search bounds (ADR 0016 §7 amendment, option E): a routing soldier weighs only its
//! nearest remembered threats.

use super::*;
use crate::{definitions::ROUTING_THREAT_LIMIT, morale::routing_threats};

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
