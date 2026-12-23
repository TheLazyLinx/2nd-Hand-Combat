//! Where a halted squad's line forms once a new man leads it (ADR 0018 §2, amendment of 23 December
//! 2026). The line forms in front of its leader. When he fell, the next man took over from his
//! place *in* the line, so the line formed again in front of him: defenders walked out in front of
//! the wall they held, a few metres for every leader lost. The line now stays where the fallen
//! leader had it.
//!
//! Invariants:
//! - Only squads that hold, on the Hold mission or by a Hold order, once halted. Any other squad
//!   forms on its leader wherever he is.
//! - A squad that marches, by order or back to its position, forms on its leader until he halts.
//!   The leader who halted it can still shift it, by moving to cover nearby.
//! - Whoever leads after him leads from his own place in the line.
//! - Reads and writes only the squad's own state. No RNG.

use super::GroupFormationState;
use crate::{
    types::{Mission, OrderPayload, Point},
    unit::Unit,
};

/// The spot a halted squad's line forms on: where the leader who halted it stands, or fell.
#[derive(Clone, Copy, Debug)]
pub(super) struct Post {
    at: Point,
    leader_idx: usize,
}

/// The point `g`'s line forms on this tick, and whether its leader has a place in the line.
/// `order`: what the leader has been ordered to do, if anything.
pub(super) fn update(
    g: &mut GroupFormationState,
    units: &[Unit],
    leader_idx: usize,
    order: Option<OrderPayload>,
) -> (Point, bool) {
    let leader = &units[leader_idx];
    let here = leader.nav.position;
    let en_route = leader.en_route();
    let far_goal = leader
        .nav
        .goal
        .is_some_and(|goal| goal.distance(here) > leader.def.tactics.reposition_radius);
    let holds = leader.doctrine.mission == Mission::Hold
        || matches!(order, Some(OrderPayload::Hold { .. }));
    if !holds || en_route && (order.is_some() || far_goal) {
        g.post = None;
    } else if g
        .post
        .map_or(!en_route, |post| post.leader_idx == leader_idx)
    {
        g.post = Some(Post {
            at: here,
            leader_idx,
        });
    }
    g.post.map_or((here, false), |post| {
        (post.at, post.leader_idx != leader_idx)
    })
}

#[cfg(test)]
#[path = "post_tests.rs"]
mod tests;
