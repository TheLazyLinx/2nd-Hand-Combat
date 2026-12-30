//! Stalemate watch: how long it has been since anything happened in the battle (ADR 0020
//! amendment, #133), and how long it has been fought without a man lost (#208).
//!
//! Invariants:
//! - A battle also ends after `FRUITLESS_SECONDS` of fighting in which neither side loses a man,
//!   dead, down, captured or broken, however much they move and shoot. Only seconds with a round or
//!   a blast in the last `LULL_SECONDS` count, so a march between two fights is not held against it.
//! - A zone changing hands starts that count again: the sides then have something new to fight over.
//! - That count stands still, without starting again, while a zone is being captured, a battery has a
//!   fire mission it can shoot, or orders or a plan's clock are due.
//! - Something happens on a tick when a soldier moves, a round or a blast lands, an objective is
//!   contested or part-captured, a battery still has a fire mission it can shoot, an order is on
//!   its way, or a squad's plan waits on a clock.
//! - A plan that waits on an event (an arrival, a capture, another squad's step) does not count:
//!   with no one moving or firing the event cannot come about, and the wait would never end.
//! - While the player's officer has men who can take his orders the battle is the player's to end: a quiet one goes
//!   on, and fruitless fighting ends it only by his enemy breaking off (`results::evaluate`).
//! - The watch only reads the battle and draws no randomness: until it ends a battle, that battle
//!   is the one that would have been fought without it.

use super::Battle;
use crate::definitions::STEP;

/// A battle in which nothing happens for this long is over.
pub(crate) const STALEMATE_SECONDS: f64 = 300.0;

/// Fighting that costs neither side a man for this long is over. In 62 battles of the five built-in
/// 1914 scenarios men still fell after at most 244 s of it, but for one after 509 s.
pub(crate) const FRUITLESS_SECONDS: f64 = 300.0;

/// Fighting counts as going on for this long after a round or a blast.
const LULL_SECONDS: f64 = 30.0;

/// What the watch remembers of the battle so far.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StalemateWatch {
    /// The last tick on which something happened.
    last_active: u32,
    /// The last tick on which a round or a blast landed.
    last_impact: Option<u32>,
    /// Ticks of fighting since a man was last lost or a zone changed hands.
    fruitless: u32,
    /// Men able to fight after the last tick.
    able: usize,
}

impl StalemateWatch {
    /// Notes whether tick `tick` was `active`; true once the battle has been still long enough.
    fn record(&mut self, active: bool, tick: u32) -> bool {
        if active {
            self.last_active = tick;
        }
        f64::from(tick - self.last_active) * STEP >= STALEMATE_SECONDS - 1e-9
    }

    /// Counts tick `tick` of fighting with `able` men left, unless something is `due`; true once
    /// the fighting has gone on long enough without a loss.
    fn record_fighting(&mut self, impact: bool, able: usize, due: bool, tick: u32) -> bool {
        if impact {
            self.last_impact = Some(tick);
        }
        if able < self.able {
            self.fruitless = 0;
        }
        self.able = able;
        let fighting = self
            .last_impact
            .is_some_and(|last| f64::from(tick - last) * STEP <= LULL_SECONDS);
        if fighting && !due {
            self.fruitless += 1;
        }
        f64::from(self.fruitless) * STEP >= FRUITLESS_SECONDS - 1e-9
    }
}

impl Battle {
    /// Updates the watch at the end of a tick; true when the battle has reached a stalemate.
    pub(super) fn watch_for_stalemate(&mut self) -> bool {
        let impact = self
            .recent_impacts
            .last()
            .is_some_and(|e| e.tick == self.tick);
        let shells = crate::artillery::fire_pending(&self.scenario.map, &self.units, self.tick);
        let due = shells || self.orders.due(&self.scenario, &self.units, self.tick);
        let able = self
            .units
            .iter()
            .filter(|u| u.is_combat_effective())
            .count();
        let capturing = self.objectives.any_being_captured();
        if self.objectives.captured_at(self.tick) {
            self.stalemate.fruitless = 0;
        }
        let fruitless = self
            .stalemate
            .record_fighting(impact, able, due || capturing, self.tick);
        let active = shells
            || impact
            || self.moved.contains(&true)
            || self.objectives.any_in_dispute()
            || self
                .orders
                .awaiting_time(&self.scenario, &self.units, self.tick);
        self.stalemate.record(active, self.tick) || fruitless
    }
}

#[cfg(test)]
#[path = "stalemate_tests.rs"]
mod tests;
