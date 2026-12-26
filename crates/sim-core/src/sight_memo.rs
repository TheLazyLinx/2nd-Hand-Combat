//! Remembered sight checks: whether one man can detect another, kept for as long as neither has
//! changed anything the check reads (where he is, his body, how far he sees). Most checks of a
//! fire fight are between men who have not stirred since the last one.
//!
//! Invariants:
//! - A remembered answer is always the one a fresh check would give, so battles play the same with
//!   or without it; debug builds, and so every test battle, check each one. The memory is part of `TerrainCache`, and a shell that changes the ground
//!   rebuilds that: no answer outlives the ground it was worked out on.
//! - Answers are used only inside a pass over all observers (`begin_pass` to `end_pass`), during
//!   which nobody changes. Outside one, every check is fresh.
//! - The table has a fixed largest size. Two pairs sharing a slot displace each other, and the
//!   displaced one is checked afresh.

use crate::{
    definitions::UnitSpec,
    types::Point,
    unit::{Body, Unit},
};
use std::cell::RefCell;

/// Most pairs remembered at a time: every ordered pair of 256 men.
const MAX_SLOTS: usize = 1 << 16;

/// What a sight check reads of a man, as observer or as target.
#[derive(Clone, Copy)]
struct Seen {
    position: Point,
    spec: &'static UnitSpec,
    crouch: f64,
    range: f64,
}

impl Seen {
    fn of(unit: &Unit) -> Self {
        let Body { spec, crouch } = unit.body();
        Self {
            position: unit.nav.position,
            spec,
            crouch,
            range: unit.spotting_range(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.position == other.position
            && std::ptr::eq(self.spec, other.spec)
            && self.crouch == other.crouch
            && self.range == other.range
    }
}

/// The answers for one ordered pair, unrevealed and revealed, under the stamps both men had.
#[derive(Clone, Copy, Default)]
struct Pair {
    observer: u64,
    target: u64,
    detected: [Option<bool>; 2],
}

#[derive(Clone, Default)]
struct Memo {
    in_pass: bool,
    /// Per unit: how he was on the latest pass, with a stamp no other man or moment has had.
    men: Vec<(Seen, u64)>,
    last_stamp: u64,
    /// A power of two long.
    pairs: Vec<Pair>,
}

/// See the module header.
#[derive(Clone, Default)]
pub(crate) struct SightMemo(RefCell<Memo>);

impl SightMemo {
    /// Opens a pass over `units`: whoever changed since the last one gets a new stamp, which
    /// retires every answer about him.
    pub(crate) fn begin_pass(&self, units: &[Unit]) {
        let memo = &mut *self.0.borrow_mut();
        if memo.men.len() != units.len() {
            memo.men.clear();
            let slots = units.len().saturating_mul(units.len()).clamp(1, MAX_SLOTS);
            memo.pairs.clear();
            memo.pairs
                .resize(slots.next_power_of_two(), Pair::default());
        }
        for (i, unit) in units.iter().enumerate() {
            let now = Seen::of(unit);
            if memo.men.get(i).is_some_and(|(was, _)| was.same(&now)) {
                continue;
            }
            // Stamps start at 1: 0 marks an empty slot.
            memo.last_stamp += 1;
            let man = (now, memo.last_stamp);
            match memo.men.get_mut(i) {
                Some(slot) => *slot = man,
                None => memo.men.push(man),
            }
        }
        memo.in_pass = true;
    }

    /// Closes the pass: units may change again.
    pub(crate) fn end_pass(&self) {
        self.0.borrow_mut().in_pass = false;
    }

    /// Whether unit `observer` detects unit `target`: remembered, or from `check`.
    #[inline]
    pub(crate) fn detects(
        &self,
        observer: usize,
        target: usize,
        revealed: bool,
        check: impl Fn() -> bool,
    ) -> bool {
        let memo = &mut *self.0.borrow_mut();
        if !memo.in_pass {
            return check();
        }
        let stamps = (memo.men[observer].1, memo.men[target].1);
        let slot = (observer * memo.men.len() + target) & (memo.pairs.len() - 1);
        let pair = &mut memo.pairs[slot];
        if (pair.observer, pair.target) != stamps {
            *pair = Pair {
                observer: stamps.0,
                target: stamps.1,
                detected: [None; 2],
            };
        }
        let answer = *pair.detected[usize::from(revealed)].get_or_insert_with(&check);
        debug_assert_eq!(answer, check(), "stale sight of {target} by {observer}");
        answer
    }

    /// Whether the latest pass left an answer for this pair that still stands.
    #[cfg(test)]
    fn remembers(&self, observer: usize, target: usize) -> bool {
        let memo = self.0.borrow();
        let slot = (observer * memo.men.len() + target) & (memo.pairs.len() - 1);
        let pair = memo.pairs[slot];
        (pair.observer, pair.target) == (memo.men[observer].1, memo.men[target].1)
    }
}

#[cfg(test)]
#[path = "sight_memo_tests.rs"]
mod tests;
