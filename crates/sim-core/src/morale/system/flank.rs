//! Whether a man is flanked (ADR 0014 §4, amendment of 30 December 2026): how the enemies he knows
//! of lie about his front.
//!
//! Invariant: the answer does not depend on how many enemies he knows or in what order they come.

#[cfg(test)]
#[path = "flank_tests.rs"]
mod tests;

/// How the known enemies lie about a man's front, in radians off it. It keeps only the extremes, so
/// neither their number nor their order matters.
pub(super) struct Spread {
    /// The farthest to either side: negative on his left, positive on his right.
    left: f64,
    right: f64,
    ahead: bool,
    beside_or_behind: bool,
}

impl Default for Spread {
    fn default() -> Self {
        Self {
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            ahead: false,
            beside_or_behind: false,
        }
    }
}

impl Spread {
    /// Of enemies `toward` whom he looks along those vectors, for a man facing `front`.
    pub(super) fn about(front: (f64, f64), toward: impl Iterator<Item = (f64, f64)>) -> Self {
        let mut spread = Self::default();
        toward.for_each(|t| spread.add(front, t));
        spread
    }

    fn add(&mut self, front: (f64, f64), toward: (f64, f64)) {
        let along = front.0 * toward.0 + front.1 * toward.1;
        let across = front.0 * toward.1 - front.1 * toward.0;
        let off = across.atan2(along);
        self.left = self.left.min(off);
        self.right = self.right.max(off);
        if along > 0.0 {
            self.ahead = true;
        } else {
            self.beside_or_behind = true;
        }
    }

    /// He has an enemy ahead and another beside or behind him, more than `arc` (at most a right
    /// angle) apart. Enemies all on one side of him do not flank him: he can turn to face them.
    ///
    /// The extremes give the arc exactly here: with one enemy ahead and one not, those on both
    /// sides of his front always span more than a right angle, whichever way round they lie.
    pub(super) fn flanks(&self, arc: f64) -> bool {
        self.ahead && self.beside_or_behind && self.right - self.left > arc
    }
}
