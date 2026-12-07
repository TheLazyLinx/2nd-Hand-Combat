//! Heavy machine gun lay and ranged-in sectors (ADR 0026 §4, §4a).
//!
//! Inside its traverse arc a gun lays on a new target in `MG_LAY_NEW_SECONDS` (doubled for an
//! untrained gunner); walking bursts onto the same target or zone costs nothing. After the gun has
//! turned (a pivot or a new set-up) the first lay is the full `MG_LAY_FULL_SECONDS`. Both scale by
//! the gunner's stress (wounds and suppression, ADR 0026 §5).
//!
//! A gun fires centred only on ground it has ranged. Outside a ranged-in facing, the first burst
//! on a target carries a ranging error along the line of fire, drawn from the battle RNG in
//! execution. Each burst whose strike the gunner sees halves it, and once it is inside the burst's
//! beaten-zone depth the facing counts as ranged in. A gun left emplaced and idle in one facing
//! ranges it in after `RANGING_TIME_SECONDS`. Moving the gun clears its ranged-in facings.
//!
//! Invariant: fixed-size state per mount (at most `MAX_RANGED_FACINGS` facings), no per-tick
//! allocation, and no RNG outside a burst.

use super::crew::angle_diff;
use crate::{
    aim::timing::{seconds_to_ticks, AimKey},
    dispersion,
    types::Point,
};

// Provisional constants (ADR 0026 §4, §4a), calibrated in Sprint G Phase 42.
pub(crate) const MG_LAY_NEW_SECONDS: f64 = 0.5;
pub(crate) const MG_LAY_FULL_SECONDS: f64 = 1.0;
pub(crate) const MG_UNTRAINED_LAY_MULT: f64 = 2.0;
/// Ranging error σ as a share of the range.
pub(crate) const RANGING_ERROR_FRACTION: f64 = 0.10;
/// A ranging error inside this depth (metres) lands in the burst's beaten zone: ranged in.
pub(crate) const RANGED_IN_DEPTH_M: f64 = 10.0;
pub(crate) const RANGING_TIME_SECONDS: f64 = 120.0;
pub(crate) const MAX_RANGED_FACINGS: usize = 4;
/// A gun moved farther than this has left the ground it ranged.
const MOVED_M: f64 = 0.5;
const SAME_FACING_RAD: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
pub(crate) struct GunLay {
    /// What the gun is laid (or laying) on, and the tick the lay is done.
    pub target: Option<AimKey>,
    pub ready_tick: u32,
    /// Facing at the last lay: a turn since then makes the next lay a full one.
    laid_facing: f64,
    /// Where the gun ranged its facings.
    position: Point,
    ranged: [f64; MAX_RANGED_FACINGS],
    ranged_count: usize,
    /// Slot the next ranged facing overwrites once all are used (oldest first).
    ranged_next: usize,
    /// Current ranging error: the target and the signed offset (metres, along the line of fire).
    pub error: Option<(AimKey, f64)>,
    /// Offset the last burst was fired with (metres; 0 on ranged-in ground).
    pub last_offset: f64,
    /// Facing and tick from which the gun has stood idle in it.
    settled_facing: f64,
    settled_since: u32,
}

impl GunLay {
    /// A gun at `position` facing `facing`; `ranged_in` ranges its arc from the start.
    pub(crate) fn new(position: Point, facing: f64, ranged_in: bool) -> Self {
        let mut lay = Self {
            target: None,
            ready_tick: 0,
            laid_facing: facing,
            position,
            ranged: [0.0; MAX_RANGED_FACINGS],
            ranged_count: 0,
            ranged_next: 0,
            error: None,
            last_offset: 0.0,
            settled_facing: facing,
            settled_since: 0,
        };
        if ranged_in {
            lay.record(facing);
        }
        lay
    }

    fn record(&mut self, facing: f64) {
        if self.ranged[..self.ranged_count]
            .iter()
            .any(|&f| angle_diff(f, facing) <= SAME_FACING_RAD)
        {
            return;
        }
        if self.ranged_count < MAX_RANGED_FACINGS {
            self.ranged[self.ranged_count] = facing;
            self.ranged_count += 1;
        } else {
            self.ranged[self.ranged_next] = facing;
            self.ranged_next = (self.ranged_next + 1) % MAX_RANGED_FACINGS;
        }
    }

    /// True when `bearing` lies in a ranged-in arc (`half_arc` either side of a ranged facing).
    pub(crate) fn ranged_in(&self, bearing: f64, half_arc: f64) -> bool {
        self.ranged[..self.ranged_count]
            .iter()
            .any(|&f| angle_diff(bearing, f) <= half_arc + 1e-9)
    }

    /// Per-tick bookkeeping for an emplaced, crewed gun: a move clears its ranged ground, a turn
    /// restarts the idle clock, and enough idle time in one facing ranges it in.
    pub(crate) fn settle(&mut self, position: Point, facing: f64, tick: u32) {
        if position.distance(self.position) > MOVED_M {
            self.position = position;
            self.ranged_count = 0;
            self.ranged_next = 0;
            self.error = None;
            self.target = None;
            self.settled_since = tick;
        }
        if angle_diff(facing, self.settled_facing) > SAME_FACING_RAD {
            self.settled_facing = facing;
            self.settled_since = tick;
        } else if tick.saturating_sub(self.settled_since) >= seconds_to_ticks(RANGING_TIME_SECONDS)
        {
            self.record(facing);
        }
    }

    /// Lays on `key` and reports whether the gun is laid this tick. A new key starts a lay of
    /// `MG_LAY_NEW_SECONDS`, or `MG_LAY_FULL_SECONDS` if the gun has turned since its last lay,
    /// scaled by training and `stress`.
    pub(crate) fn laid_on(
        &mut self,
        key: AimKey,
        facing: f64,
        trained: bool,
        stress: f64,
        tick: u32,
    ) -> bool {
        if self.target == Some(key) && angle_diff(facing, self.laid_facing) <= SAME_FACING_RAD {
            return tick >= self.ready_tick;
        }
        let turned = angle_diff(facing, self.laid_facing) > SAME_FACING_RAD;
        let base = if turned {
            MG_LAY_FULL_SECONDS
        } else {
            MG_LAY_NEW_SECONDS
        };
        let training = if trained { 1.0 } else { MG_UNTRAINED_LAY_MULT };
        self.target = Some(key);
        self.laid_facing = facing;
        self.ready_tick = tick + seconds_to_ticks(base * training * stress).max(1);
        false
    }

    /// Ranging offset (metres along the line of fire) for a burst on `key` at `bearing` and
    /// `range`: zero inside a ranged-in arc, else the current error, drawn on the first burst.
    pub(crate) fn ranging_offset(
        &mut self,
        key: AimKey,
        bearing: f64,
        range: f64,
        half_arc: f64,
        rng: &mut u64,
    ) -> f64 {
        if self.ranged_in(bearing, half_arc) {
            self.error = None;
            self.last_offset = 0.0;
            return 0.0;
        }
        self.last_offset = match self.error {
            Some((k, offset)) if k == key => offset,
            _ => {
                let (z, _) = dispersion::sample_standard_normal_pair(rng);
                let offset = z * RANGING_ERROR_FRACTION * range;
                self.error = Some((key, offset));
                offset
            }
        };
        self.last_offset
    }

    /// After a burst: the gun was busy (the idle clock restarts), and a strike the gunner saw
    /// halves the ranging error; inside the beaten-zone depth the facing is ranged in.
    pub(crate) fn after_burst(&mut self, strike_seen: bool, facing: f64, tick: u32) {
        self.settled_since = tick;
        let Some((key, offset)) = self.error else {
            return;
        };
        if !strike_seen {
            return;
        }
        let corrected = 0.5 * offset;
        if corrected.abs() < RANGED_IN_DEPTH_M {
            self.error = None;
            self.record(facing);
        } else {
            self.error = Some((key, corrected));
        }
    }

    #[cfg(test)]
    pub(crate) fn ranged_facings(&self) -> &[f64] {
        &self.ranged[..self.ranged_count]
    }
}

#[cfg(test)]
#[path = "lay_tests.rs"]
mod tests;
