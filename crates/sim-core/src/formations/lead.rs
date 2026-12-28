//! Where a man on the march aims for his place in the squad (ADR 0018 §2, amendment of 23 December
//! 2026). He decides once or twice a second. Making for where his place was at that moment, he
//! reached it and stood until his next decision, so squads marched stop and go. He makes for where
//! his place will be by then. Where the way bends he can still be there early, and then he decides
//! again at once.
//!
//! Invariant: reads only the man and the leader he follows: position, pace and goal. No RNG.

use super::FormationSystem;
use crate::{definitions::STEP, types::Point, unit::Unit};

/// How far ahead he looks: his longest wait between decisions (`quiet_decision_interval_ticks`),
/// with a little to spare.
const LEAD_DECISIONS: f64 = 1.25;

/// `place`, moved on by how far `leader` will march towards his goal before the man who follows
/// him decides again.
pub(super) fn ahead(place: Point, leader: &Unit) -> Point {
    let from = leader.nav.position;
    let Some(goal) = leader.nav.goal.filter(|_| leader.en_route()) else {
        return place;
    };
    let speed = leader.nav.movement_multiplier * leader.def.speed;
    let wait = f64::from(leader.def.tactics.quiet_decision_interval_ticks) * STEP;
    let share = (LEAD_DECISIONS * wait * speed / from.distance(goal)).min(1.0);
    Point {
        x: place.x + (goal.x - from.x) * share,
        y: place.y + (goal.y - from.y) * share,
    }
}

impl FormationSystem {
    /// Whether the man at `i` has come to where he was going while his leader marches on. He looks
    /// for his place again at once, or he would stand until his next turn to decide.
    pub(crate) fn marches_on(&self, i: usize, units: &[Unit], tick: u32) -> bool {
        let there = units[i].nav.goal.is_some() && !units[i].en_route();
        there && (self.directive(i, units, false, tick)).is_some_and(|follow| follow.leader_moving)
    }
}

#[cfg(test)]
#[path = "lead_tests.rs"]
mod tests;
