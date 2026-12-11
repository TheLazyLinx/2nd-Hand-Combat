//! Shared helpers for `sim-core` integration tests: the scenario builders (`builders.rs`) and the
//! documented ADR 0023 §3 single-hit trauma contract, so tests can assert exact wound outcomes
//! instead of "some damage happened".

#![allow(
    dead_code,
    reason = "each integration test binary uses only some of these shared helpers"
)]

pub mod builders;

use sim_core::{HitZone, InjuryState, WoundSnapshot};

/// Reference damage of the ADR 0023 §3 trauma table (the 1914 service rifle).
const REF_DAMAGE: f64 = 55.0;

/// Condition loss range one hit of `damage` on `zone` rolls before injury-state clamps
/// (ADR 0023 §3: Head 60–90, Torso 28–46, Limb 18–30 at reference damage, no helmet).
pub fn condition_loss_range(zone: HitZone, damage: f64) -> (f64, f64) {
    let severity = (damage / REF_DAMAGE).clamp(0.20, 2.5);
    let (lo, hi) = match zone {
        HitZone::Head => (60.0, 90.0),
        HitZone::Torso => (28.0, 46.0),
        HitZone::Limb => (18.0, 30.0),
    };
    (lo * severity, hi * severity)
}

/// Asserts `after` is a possible result of one hit of `damage` on a previously unhurt soldier at
/// `before` condition (ADR 0023 §3): walking wounded lose a loss inside the zone's range; WIA keep
/// the rolled remainder but at least `12` (`8` after a collapse); KIA sit at `0`. Returns the zone.
pub fn assert_first_hit(before: f64, after: &WoundSnapshot, damage: f64, context: &str) -> HitZone {
    let zone = after
        .last_hit_zone
        .unwrap_or_else(|| panic!("{context}: a hit must record its zone"));
    let (lo, hi) = condition_loss_range(zone, damage);
    let c = after.condition;
    let eps = 1e-9;
    let ok = match after.injury {
        InjuryState::Killed => c == 0.0,
        InjuryState::Incapacitated => {
            c >= (before - hi).max(8.0) - eps && c <= (before - lo).max(12.0) + eps
        }
        InjuryState::LightlyWounded => {
            let loss = before - c;
            loss >= lo - eps && loss <= hi + eps
        }
        InjuryState::Healthy => false,
    };
    assert!(
        ok,
        "{context}: {zone:?} hit of {damage} on condition {before} cannot leave {:?} at {c} \
         (loss range {lo}..{hi})",
        after.injury
    );
    zone
}
