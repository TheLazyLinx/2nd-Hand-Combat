//! Condition slows cycling and aiming (ADR 0026 §5): wounds, fatigue and suppression lengthen a
//! soldier's weapon cycle and his line-up. Re-exported from `timing`.
//!
//! Invariants: pure functions of the soldier's own state; no RNG.

use crate::unit::Unit;

/// Cycling slows above 50 exertion, up to this multiplier at 100 (provisional).
pub(crate) const FATIGUE_CYCLE_MAX: f64 = 1.3;
/// `k` in `1 + k · suppression / 100 · (1 − drill)` (provisional).
pub(crate) const SUPPRESSION_CYCLE_FACTOR: f64 = 1.0;

/// Stress on the line-up (ADR 0026 §5): wounds, and suppression for everyone through the same
/// slot that widens his spread.
pub(crate) fn line_up_stress(unit: &Unit) -> f64 {
    let suppression = unit.morale.as_ref().map_or(1.0, |m| {
        1.0 + m.spec.suppression_aim_factor * m.suppression / 100.0
    });
    crate::wounds::dispersion_multiplier(unit) * suppression
}

/// Condition multiplier on cycling and reloading (ADR 0026 §5): wounds (the ADR 0023 curve),
/// fatigue above 50 exertion, and suppression, which a well-drilled soldier barely feels.
pub(crate) fn cycle_multiplier(unit: &Unit) -> f64 {
    let wounds = crate::wounds::dispersion_multiplier(unit);
    let Some(m) = &unit.morale else {
        return wounds;
    };
    let fatigue = 1.0 + (FATIGUE_CYCLE_MAX - 1.0) * ((m.exertion - 50.0).max(0.0) / 50.0);
    let drill = unit.def.drill.clamp(0.0, 1.0);
    let suppression = 1.0 + SUPPRESSION_CYCLE_FACTOR * m.suppression / 100.0 * (1.0 - drill);
    wounds * fatigue * suppression
}
