//! How long a soldier keeps firing at a suspected spot that shows him nobody to shoot (ADR 0019,
//! amendment of 25 December 2026): two magazines, then he holds his fire on that spot.
//!
//! Invariants: counts only his own rounds, reads no enemy, and draws no randomness. An aimed shot
//! at an enemy clears the count, and a spot elsewhere starts a new one.

use crate::{definitions::WeaponSpec, types::Point};

/// Full magazines he fires at one suspected spot.
const MAGAZINES: u32 = 2;
/// Rounds per magazine for a weapon without one.
const LOOSE_ROUNDS: u32 = 5;
/// A spot farther than this from where the count began is another spot (provisional).
const SAME_SPOT_M: f64 = 25.0;

/// Rounds he has fired at a suspected spot since his last aimed shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlindFire {
    spot: Point,
    rounds: u32,
}

impl BlindFire {
    /// Whether he has given `spot` all the rounds from `weapon` it gets.
    pub(super) fn spent(self, spot: Point, weapon: &WeaponSpec) -> bool {
        let magazine = weapon.magazine.map_or(LOOSE_ROUNDS, |m| m.capacity);
        self.covers(spot) && self.rounds >= MAGAZINES * magazine
    }

    /// The count after one more round at `spot`.
    pub(super) fn after_round(count: Option<Self>, spot: Point) -> Self {
        match count.filter(|c| c.covers(spot)) {
            Some(c) => BlindFire {
                rounds: c.rounds + 1,
                ..c
            },
            None => BlindFire { spot, rounds: 1 },
        }
    }

    fn covers(self, spot: Point) -> bool {
        self.spot.distance(spot) <= SAME_SPOT_M
    }
}

#[cfg(test)]
#[path = "blind_tests.rs"]
mod tests;
