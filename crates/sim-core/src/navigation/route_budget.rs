//! How much route searching the movement stage does in one tick, counted in map cells expanded, so
//! that an order to a whole force does not have every man plan his way in the same instant
//! (ADR 0001).
//!
//! Invariants:
//! - Men are served in unit-index order from the first one refused last tick, so nobody waits
//!   behind men who have already planned.
//! - The count is of cells, never of time, so the same battle always plays the same.

use crate::definitions::ROUTE_CELLS_PER_TICK;

#[derive(Clone)]
pub(crate) struct RouteBudget {
    /// Cells left to this tick's movement.
    left: usize,
    /// The first man refused a search this tick.
    refused: Option<usize>,
}

/// No limit, for searches outside the movement stage.
impl Default for RouteBudget {
    fn default() -> Self {
        Self {
            left: usize::MAX,
            refused: None,
        }
    }
}

impl RouteBudget {
    /// Opens a tick's movement for `units` men; returns the index of the man to serve first.
    pub(crate) fn start_tick(&mut self, units: usize) -> usize {
        self.left = ROUTE_CELLS_PER_TICK;
        self.refused.take().filter(|&i| i < units).unwrap_or(0)
    }

    #[inline]
    pub(super) fn count_cell(&mut self) {
        self.left = self.left.saturating_sub(1);
    }

    /// Whether another search may start. The last one to start may overrun.
    pub(super) fn allows(&self) -> bool {
        self.left > 0
    }

    /// Notes that man `i` has to wait for the next tick.
    pub(crate) fn refuse(&mut self, i: usize) {
        self.refused.get_or_insert(i);
    }
}

#[cfg(test)]
#[path = "route_budget_tests.rs"]
mod tests;
