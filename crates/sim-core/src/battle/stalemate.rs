//! Stalemate watch: how long it has been since anything happened in the battle (ADR 0020
//! amendment, #133).
//!
//! Invariants:
//! - Something happens on a tick when a soldier moves, a round or a blast lands, an objective is
//!   contested or part-captured, a battery still has a fire mission it can shoot, an order is on
//!   its way, or a squad's plan waits on a clock.
//! - A plan that waits on an event (an arrival, a capture, another squad's step) does not count:
//!   with no one moving or firing the event cannot come about, and the wait would never end.
//! - While the player's officer can give orders the battle is the player's to end, so Officer Mode
//!   never reaches a stalemate before he falls without a successor.
//! - The watch only reads the battle and draws no randomness: until it ends a battle, that battle
//!   is the one that would have been fought without it.

use super::Battle;
use crate::definitions::STEP;

/// A battle in which nothing happens for this long is over.
pub(crate) const STALEMATE_SECONDS: f64 = 300.0;

/// The last tick on which something happened.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StalemateWatch {
    last_active: u32,
}

impl StalemateWatch {
    /// Notes whether tick `tick` was `active`; true once the battle has been still long enough.
    fn record(&mut self, active: bool, tick: u32) -> bool {
        if active {
            self.last_active = tick;
        }
        f64::from(tick - self.last_active) * STEP >= STALEMATE_SECONDS - 1e-9
    }
}

impl Battle {
    /// Updates the watch at the end of a tick; true when the battle has reached a stalemate.
    pub(super) fn watch_for_stalemate(&mut self) -> bool {
        let active = self.moved.contains(&true)
            || self
                .recent_impacts
                .last()
                .is_some_and(|e| e.tick == self.tick)
            || self.objectives.any_in_dispute()
            || crate::artillery::fire_pending(&self.scenario.map, &self.units)
            || self
                .orders
                .awaiting_time(&self.scenario, &self.units, self.tick);
        self.stalemate.record(active, self.tick)
    }
}

#[cfg(test)]
#[path = "stalemate_tests.rs"]
mod tests;
