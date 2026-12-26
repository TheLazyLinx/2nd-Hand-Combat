//! Remembered fire postures: the posture `morale::posture` fitted to a spot against a target. A man
//! in a fire fight weighs the same spots against the same enemy at every decision, and one fit
//! costs dozens of rays.
//!
//! Invariants:
//! - A remembered fit is always the one a fresh fitting would give: its key holds everything the
//!   fitting reads apart from the ground. Debug builds, and so every test battle, check each one. The memory is part of `TerrainCache`, and a shell that
//!   changes the ground rebuilds that: no fit outlives the ground it was worked out on.
//! - The table has a fixed size. Two fits sharing a slot displace each other, and the displaced one
//!   is worked out afresh.

use crate::{definitions::UnitSpec, morale::posture::Fit, types::Point, unit::Body};
use std::cell::RefCell;

const SLOT_BITS: u32 = 14;

/// What a fitting reads: a man of spec `standing` at `at`, firing at `body` standing at `target`.
#[derive(Clone, Copy)]
pub(crate) struct FitKey {
    pub at: Point,
    pub standing: &'static UnitSpec,
    pub target: Point,
    pub body: Body,
}

impl FitKey {
    fn same(&self, other: &Self) -> bool {
        self.at == other.at
            && self.target == other.target
            && std::ptr::eq(self.standing, other.standing)
            && std::ptr::eq(self.body.spec, other.body.spec)
            && self.body.crouch == other.body.crouch
    }

    fn slot(&self) -> usize {
        let numbers = [
            self.at.x,
            self.at.y,
            self.target.x,
            self.target.y,
            self.body.eye_height(),
        ];
        let hash = numbers.iter().fold(0_u64, |hash, n| {
            (hash.rotate_left(23) ^ n.to_bits()).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        });
        (hash >> (u64::BITS - SLOT_BITS)) as usize
    }
}

/// A fit worked out, `None` when he could not fire from there, with what it was worked out from.
type Known = (FitKey, Option<Fit>);

/// See the module header. Takes no memory until the first fit.
#[derive(Clone, Default)]
pub(crate) struct FitMemo(RefCell<Vec<Option<Known>>>);

impl FitMemo {
    /// The fit for `key`: remembered, or from `fit`.
    pub(crate) fn recall(&self, key: FitKey, fit: impl Fn() -> Option<Fit>) -> Option<Fit> {
        let slots = &mut *self.0.borrow_mut();
        if slots.is_empty() {
            slots.resize(1 << SLOT_BITS, None);
        }
        let slot = &mut slots[key.slot()];
        match slot {
            Some((known, remembered)) if known.same(&key) => {
                debug_assert_eq!(*remembered, fit(), "stale fire posture");
                *remembered
            }
            _ => slot.insert((key, fit())).1,
        }
    }

    #[cfg(test)]
    fn remembers(&self, key: FitKey) -> bool {
        let slots = self.0.borrow();
        let known = slots.get(key.slot()).copied().flatten();
        known.is_some_and(|(known, _)| known.same(&key))
    }
}

#[cfg(test)]
#[path = "fit_memo_tests.rs"]
mod tests;
