//! Where each squad goes on an order to a whole platoon. Sent to one point, the squads ended up on
//! top of each other; each now goes to its own place beside it, as they stood to each other when
//! the order took effect. Also says when a platoon has arrived.
//!
//! Invariants:
//! - A squad ordered by itself goes exactly where it was sent; only teams under it keep a place
//!   beside it.
//! - Reads only the ordered side's own men. No RNG.

use super::hierarchy::combat_effective_own_leader;
use crate::{groups, terrain::Terrain, types::*, unit::Unit};
use std::collections::BTreeSet;

/// How far from the ordered spot a squad's place may be; one farther off is drawn in to this
/// (provisional: a deployed 1914 platoon covered about this much to either side).
const PLATOON_HALF_WIDTH_M: f64 = 60.0;

/// One squad's place in the platoon.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SquadPlace {
    group_id: u32,
    /// From the ordered spot to where this squad goes.
    offset: Point,
    /// A squad that fights, not the officer's own small group.
    fights: bool,
}

fn leader_at(scenario: &Scenario, units: &[Unit], group_id: u32) -> Option<Point> {
    let id = combat_effective_own_leader(scenario, units, group_id)?;
    let i = units.binary_search_by_key(&id, |u| u.placement.id).ok()?;
    Some(units[i].nav.position)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    (values[(n - 1) / 2] + values[n / 2]) / 2.0
}

/// The places of the squads in `subtree` for an order to `group_id`, from where their leaders are
/// now. The middle is the median, so that one squad left far behind does not push the rest on.
pub(super) fn of(
    scenario: &Scenario,
    units: &[Unit],
    group_id: u32,
    subtree: &BTreeSet<u32>,
) -> Vec<SquadPlace> {
    let mut at: Vec<(SquadPlace, Point)> = Vec::new();
    for &gid in subtree {
        if let Some(position) = leader_at(scenario, units, gid) {
            let place = SquadPlace {
                group_id: gid,
                offset: Point { x: 0.0, y: 0.0 },
                fights: !groups::is_command_group(scenario, gid),
            };
            at.push((place, position));
        }
    }
    let own = at.iter().find(|(p, _)| p.group_id == group_id && p.fights);
    let middle = match own {
        Some(&(_, position)) => position,
        None => {
            let squads: Vec<Point> = at.iter().filter(|(p, _)| p.fights).map(|a| a.1).collect();
            if squads.is_empty() {
                return Vec::new();
            }
            Point {
                x: median(squads.iter().map(|p| p.x).collect()),
                y: median(squads.iter().map(|p| p.y).collect()),
            }
        }
    };
    at.into_iter()
        .map(|(place, position)| {
            let (dx, dy) = (position.x - middle.x, position.y - middle.y);
            let scale = (PLATOON_HALF_WIDTH_M / dx.hypot(dy).max(1e-9)).min(1.0);
            let offset = Point {
                x: dx * scale,
                y: dy * scale,
            };
            SquadPlace { offset, ..place }
        })
        .collect()
}

/// `payload` as it applies to squad `group_id`: a march, a position to hold or a rally point is
/// moved to the squad's own place. A charge goes at the one enemy pointed out.
pub(super) fn for_squad(
    places: &[SquadPlace],
    group_id: Option<u32>,
    payload: OrderPayload,
) -> OrderPayload {
    let Some(place) = places.iter().find(|p| Some(p.group_id) == group_id) else {
        return payload;
    };
    let shifted = |p: Point| Point {
        x: p.x + place.offset.x,
        y: p.y + place.offset.y,
    };
    match payload {
        OrderPayload::MoveAdvance { destination, route } => OrderPayload::MoveAdvance {
            destination: shifted(destination),
            route,
        },
        OrderPayload::Hold { position } => OrderPayload::Hold {
            position: position.map(shifted),
        },
        OrderPayload::FallBackRally { destination } => OrderPayload::FallBackRally {
            destination: shifted(destination),
        },
        other => other,
    }
}

/// The point `payload` sends men to, if any.
fn destination(payload: OrderPayload) -> Option<Point> {
    match payload {
        OrderPayload::MoveAdvance { destination, .. }
        | OrderPayload::FallBackRally { destination }
        | OrderPayload::RelocateEmplaced { destination, .. } => Some(destination),
        OrderPayload::Hold { position } => position,
        OrderPayload::AssaultCharge { target_point } => Some(target_point),
        _ => None,
    }
}

/// Whether `group_id` has arrived within `radius_m` of where `payload` sent it: its leader, or, for
/// an officer with squads under him, the leaders of more than half of the squads that can still
/// fight. He keeps behind them himself, and one squad pinned on the way does not hold up the rest.
pub(super) fn arrived(
    places: &[SquadPlace],
    group_id: u32,
    payload: OrderPayload,
    radius_m: f64,
    scenario: &Scenario,
    units: &[Unit],
    terrain: Terrain<'_>,
) -> bool {
    let there = |gid: u32, at: Point| {
        destination(for_squad(places, Some(gid), payload)).is_some_and(|goal| {
            at.distance(crate::formations::project_clear(terrain, goal)) <= radius_m + 1e-9
        })
    };
    if groups::is_command_group(scenario, group_id) {
        let squads: Vec<bool> = places
            .iter()
            .filter(|p| p.fights)
            .filter_map(|p| leader_at(scenario, units, p.group_id).map(|at| there(p.group_id, at)))
            .collect();
        if !squads.is_empty() {
            return 2 * squads.iter().filter(|&&s| s).count() > squads.len();
        }
    }
    super::hierarchy::combat_effective_group_leader(scenario, units, group_id)
        .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
        .is_some_and(|i| there(group_id, units[i].nav.position))
}
