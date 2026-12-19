//! Analytic bullet trajectory (ADR 0030): drop under gravity with velocity decaying along the
//! path, and the sight elevation that makes a round cross the line of sight at the range its
//! sights are set to.
//!
//! Model: speed falls exponentially with horizontal distance, `v(s) = v0·e^(−k·s)` (drag
//! proportional to `v²` with a constant coefficient `k` per metre, a flat-fire approximation).
//! Then `z''(s) = −g / v(s)²`, so the drop below the line of departure is
//! `D(s) = g / (4k²v0²) · (e^(2ks) − 1 − 2ks)`, which tends to `g·s² / (2v0²)` as `k → 0`.
//! A weapon sighted for range `R` leaves the muzzle `D(R) / R` above the line of sight, so its
//! round passes `s·D(R)/R − D(s)` above that line at distance `s`.
//!
//! Aim-low drill (ADR 0030 §3a): a rifleman whose graduated sight is set beyond the target (the
//! lowest setting, or the battle sight) holds under it by the round's rise at that range, so
//! the round arrives at his point of aim. He never holds over, and guns and fixed sights do
//! not hold at all.
//!
//! Invariants: no allocation and no randomness; a shot without `Ballistics` (generic and
//! test weapons) is traced as the straight ray it always was, bit for bit (`Arc::STRAIGHT`).

/// Standard gravity (m/s²).
const G: f64 = 9.806_65;

/// How a weapon's sights are set for a shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Sights {
    /// A rear sight with a leaf graduated from `min_m` to `max_m` every `step_m`, plus an
    /// optional fixed battle sight. The firer uses the setting nearest the range he judges (or
    /// his leader calls), never below the lowest one (ADR 0030 §3, range-estimate amendment).
    Graduated {
        battle_m: Option<f64>,
        min_m: f64,
        max_m: f64,
        step_m: f64,
    },
    /// Fixed sights regulated for one short range (pistols and revolvers).
    Fixed { zero_m: f64 },
    /// Laid for the range the gunner aims at: a heavy MG ranged onto its strike, whose aim point
    /// already carries its ranging error (`mounts::lay`).
    Ranged,
}

impl Sights {
    /// The range (metres) the sights are set to for a target `range` metres away.
    pub(crate) fn setting(self, range: f64) -> f64 {
        match self {
            Self::Graduated {
                battle_m,
                min_m,
                max_m,
                step_m,
            } => {
                let steps = ((max_m - min_m) / step_m).round();
                let leaf = min_m + ((range - min_m) / step_m).round().clamp(0.0, steps) * step_m;
                match battle_m {
                    Some(battle) if (range - battle).abs() < (range - leaf).abs() => battle,
                    _ => leaf,
                }
            }
            Self::Fixed { zero_m } => zero_m,
            Self::Ranged => range,
        }
    }
}

/// Exterior ballistics of a weapon firing its service round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ballistics {
    /// Muzzle velocity from this weapon's barrel (m/s).
    pub muzzle_velocity: f64,
    /// Velocity decay per metre of horizontal travel, a property of the bullet (`k` above).
    pub drag_per_metre: f64,
    pub sights: Sights,
}

impl Ballistics {
    /// Drop below the line of departure after `s` horizontal metres.
    #[inline]
    pub(crate) fn drop(&self, s: f64) -> f64 {
        let v0 = self.muzzle_velocity;
        let k = self.drag_per_metre;
        if k * s < 1e-9 {
            return G * s * s / (2.0 * v0 * v0);
        }
        let x = 2.0 * k * s;
        G / (4.0 * k * k * v0 * v0) * (x.exp_m1() - x)
    }

    /// How far below the target (metres) the firer aims at `range`: a graduated sight set
    /// beyond it carries the round above the line of sight, and the drill holds under by that
    /// rise. Never negative; zero for fixed sights and laid guns.
    pub(crate) fn hold_under(&self, range: f64) -> f64 {
        match self.sights {
            Sights::Graduated { .. } => {
                let sight_m = self.sights.setting(range);
                (range * self.elevation(sight_m) - self.drop(range)).max(0.0)
            }
            Sights::Fixed { .. } | Sights::Ranged => 0.0,
        }
    }

    /// Angle (radians) between bore and line of sight with the sights set for `sight_m`.
    #[inline]
    pub(crate) fn elevation(&self, sight_m: f64) -> f64 {
        if sight_m <= f64::EPSILON {
            0.0
        } else {
            self.drop(sight_m) / sight_m
        }
    }
}

/// The curve one traced round adds to its straight dispersed line: lift from the sight
/// elevation, less the drop, over a segment `length` horizontal metres long.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arc {
    ballistics: Option<Ballistics>,
    /// Sight elevation times segment length: the lift at the segment's end (metres).
    lift: f64,
    length: f64,
}

impl Arc {
    pub(super) const STRAIGHT: Arc = Arc {
        ballistics: None,
        lift: 0.0,
        length: 0.0,
    };

    /// The arc of a round fired at a target `range` horizontal metres away over a traced segment
    /// `length` horizontal metres long. Holding under tilts the line of sight down by
    /// `hold / range`, which the arc carries as less lift.
    pub(super) fn new(ballistics: Option<Ballistics>, range: f64, length: f64) -> Arc {
        let Some(b) = ballistics else {
            return Self::STRAIGHT;
        };
        let hold = if range > f64::EPSILON {
            b.hold_under(range) / range
        } else {
            0.0
        };
        Arc {
            ballistics: Some(b),
            lift: (b.elevation(b.sights.setting(range)) - hold) * length,
            length,
        }
    }

    #[inline]
    pub(super) fn is_straight(&self) -> bool {
        self.ballistics.is_none()
    }

    /// Height (metres) the arc adds to the straight line at segment parameter `t`.
    #[inline]
    pub(super) fn offset(&self, t: f64) -> f64 {
        match self.ballistics {
            None => 0.0,
            Some(b) => self.lift * t - b.drop(self.length * t),
        }
    }
}

#[cfg(test)]
#[path = "trajectory_tests.rs"]
mod tests;
