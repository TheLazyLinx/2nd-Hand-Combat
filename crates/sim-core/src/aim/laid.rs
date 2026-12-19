//! Where a soldier's rifle is laid (ADR 0026, the laid-on amendment). When he begins to aim at a
//! man or a patch of ground, his rifle stays laid on that spot until he moves, changes posture or
//! lays it elsewhere. A man who shows near that spot, while the rifle is still laid there, takes
//! only the quick follow-up line-up: the rifleman watching a known lane, a man bobbing up again
//! at his loophole, or a comrade taking a fallen man's place.
//!
//! Invariants: pure functions of the shooter's own state and his chosen target; no RNG.

use super::AimTarget;
use crate::{
    definitions::STEP,
    types::{Point, Stance},
};

/// A man showing within this distance of the laid spot is on it (provisional; as close as
/// recognition's `RECOGNISE_WITHIN_M`).
pub(crate) const LAID_WITHIN_M: f64 = 3.0;
/// The rifle stays laid this long after he began to aim there (provisional).
pub(crate) const LAID_SECONDS: f64 = 30.0;
/// He has moved off his firing place when he is this far from where he laid it.
const LAID_MOVE_M: f64 = 0.5;

/// The spot his rifle is laid on, how wide, from where and in what posture, and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Laid {
    pub at: Point,
    pub within: f64,
    pub from: Point,
    pub stance: Stance,
    pub tick: u32,
}

impl Laid {
    /// The rifle laid on `target` from `from` in `stance` at `tick`: a man's aim point, or a
    /// beaten zone's centre and its width.
    pub(crate) fn on(target: AimTarget, from: Point, stance: Stance, tick: u32) -> Self {
        let (at, within) = match target {
            AimTarget::Unit { aim_pos, .. } => (aim_pos, LAID_WITHIN_M),
            AimTarget::BeatenZone { center, radius, .. } => (center, radius.max(LAID_WITHIN_M)),
        };
        Self {
            at,
            within,
            from,
            stance,
            tick,
        }
    }

    /// Whether a man shown at `target` is on the laid spot for a shooter now at `from` in
    /// `stance` at `tick`. Only a man counts: a beaten zone is never lined up faster.
    pub(crate) fn covers(&self, target: AimTarget, from: Point, stance: Stance, tick: u32) -> bool {
        let AimTarget::Unit { aim_pos, .. } = target else {
            return false;
        };
        let held = f64::from(tick.saturating_sub(self.tick)) * STEP <= LAID_SECONDS;
        held && self.stance == stance
            && self.from.distance(from) <= LAID_MOVE_M
            && self.at.distance(aim_pos) <= self.within
    }
}

#[cfg(test)]
#[path = "laid_tests.rs"]
mod tests;
