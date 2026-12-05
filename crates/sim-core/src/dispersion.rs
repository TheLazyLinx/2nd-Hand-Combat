//! Two-term angular dispersion math (ADR 0009): MOA ↔ radians, 50%-circle-diameter convention,
//! quadrature combination, shooter modifier product, and seeded Box-Muller normal draws.
//!
//! Invariant: weapon and shooter dispersion terms are always combined in quadrature
//! (`sqrt(sigma_w^2 + sigma_s^2)`), never added linearly, and all randomness comes solely from
//! the caller's explicit battle RNG state.

use std::f64::consts::PI;

/// Radians per minute of arc: `pi / 10_800` (approx. 2.9089 cm at 100 m).
pub(crate) const RAD_PER_MOA: f64 = PI / 10_800.0;

/// Ratio of 50%-containment circle diameter to per-axis standard deviation for an isotropic 2D
/// normal distribution: `2 * sqrt(2 * ln(2))` (approx. 2.354820045).
pub(crate) const CIRCLE_50_DIAMETER_PER_SIGMA: f64 = 2.354_820_045_030_949_3;

/// Converts minutes of arc to radians.
#[inline]
pub(crate) fn moa_to_radians(moa: f64) -> f64 {
    moa * RAD_PER_MOA
}

/// Converts a catalog MOA value (50%-circle diameter) to per-axis standard deviation in radians.
#[inline]
pub(crate) fn moa_to_sigma_rad(moa: f64) -> f64 {
    moa_to_radians(moa) / CIRCLE_50_DIAMETER_PER_SIGMA
}

/// Combines two independent angular dispersion terms in quadrature (`sqrt(a^2 + b^2)`).
#[inline]
pub(crate) fn combine_quadrature(a: f64, b: f64) -> f64 {
    a.hypot(b)
}

/// Situational multipliers applied to a soldier's baseline `marksmanship_moa` shooter term.
///
/// Only `moving` is active in Phase 9 (still `1.0` during calibration); `stance`, `fatigue`,
/// `suppression`, and `morale` are reserved slots for later sprints and plug into this same
/// product without changing the dispersion model.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShooterModifiers {
    pub moving: f64,
    // Reserved slots for future phases (all 1.0 in Phase 9):
    pub stance: f64,
    pub fatigue: f64,
    pub suppression: f64,
    pub morale: f64,
    /// Equipment penalty such as a fixed bayonet (ADR 0015); `1.0` otherwise.
    pub equipment: f64,
    /// Wound and combat-fitness dispersion penalty (ADR 0023); `1.0` otherwise.
    pub wounds: f64,
}

impl ShooterModifiers {
    #[inline]
    pub(crate) const fn with_moving(moving: f64) -> Self {
        Self {
            moving,
            stance: 1.0,
            fatigue: 1.0,
            suppression: 1.0,
            morale: 1.0,
            equipment: 1.0,
            wounds: 1.0,
        }
    }

    #[inline]
    pub(crate) fn product(self) -> f64 {
        self.moving
            * self.stance
            * self.fatigue
            * self.suppression
            * self.morale
            * self.equipment
            * self.wounds
    }
}

/// Computes combined per-axis angular standard deviation (radians) from a weapon/throw MOA term
/// and a shooter's `marksmanship_moa` scaled by situational modifiers.
#[inline]
pub(crate) fn total_sigma_rad(
    weapon_moa: f64,
    marksmanship_moa: f64,
    modifiers: ShooterModifiers,
) -> f64 {
    let sigma_weapon = moa_to_sigma_rad(weapon_moa);
    let sigma_shooter = moa_to_sigma_rad(marksmanship_moa * modifiers.product());
    combine_quadrature(sigma_weapon, sigma_shooter)
}

/// Advances the battle's seeded SplitMix64 RNG and returns a uniform `f64` in `[0, 1)`.
/// SplitMix64 avoids low-seed zero-bit bias so even seed `1` produces unbiased Box-Muller draws
/// starting from the very first shot or grenade.
#[inline]
pub(crate) fn next_uniform(rng: &mut u64) -> f64 {
    *rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *rng;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / ((1_u64 << 53) as f64)
}

/// Draws two independent standard normal variates `N(0, 1)` via Box-Muller using two draws from
/// the battle's seeded RNG stream.
#[inline]
pub(crate) fn sample_standard_normal_pair(rng: &mut u64) -> (f64, f64) {
    // Clamp u1 away from 0 to keep ln(u1) finite for every possible RNG output.
    let u1 = next_uniform(rng).max(f64::MIN_POSITIVE);
    let u2 = next_uniform(rng);
    let radius = (-2.0 * u1.ln()).sqrt();
    let theta = 2.0 * PI * u2;
    let (s, c) = theta.sin_cos();
    (radius * c, radius * s)
}

/// Draws independent `(horizontal, vertical)` angular errors in radians from `N(0, sigma_rad^2)`.
#[inline]
pub(crate) fn sample_angular_error(rng: &mut u64, sigma_rad: f64) -> (f64, f64) {
    let (z_h, z_v) = sample_standard_normal_pair(rng);
    (z_h * sigma_rad, z_v * sigma_rad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moa_to_radians_matches_exact_arcminute_definition() {
        let one_moa = moa_to_radians(1.0);
        assert!((one_moa - PI / 10_800.0).abs() < 1e-15);
        // 1 MOA at 100 m is approximately 2.9089 cm.
        assert!((one_moa * 100.0 - 0.029_088_82).abs() < 1e-7);
        assert!((moa_to_radians(60.0) - PI / 180.0).abs() < 1e-14);
    }

    #[test]
    fn fifty_percent_circle_diameter_convention_matches_rayleigh_median() {
        // For circular normal with per-axis sigma, P(R <= r) = 1 - exp(-r^2 / (2 * sigma^2)).
        // At diameter D = 2r = 10 MOA, P(R <= D/2) must equal 0.5.
        let moa = 10.0;
        let sigma = moa_to_sigma_rad(moa);
        let half_angle = moa_to_radians(moa) * 0.5;
        let prob_inside = 1.0 - (-half_angle * half_angle / (2.0 * sigma * sigma)).exp();
        assert!((prob_inside - 0.5).abs() < 1e-12);
        // Also verify against the ADR formula 2 * sqrt(2 * ln(2)) ≈ 2.3548.
        let expected_factor = 2.0 * (2.0_f64 * 2.0_f64.ln()).sqrt();
        assert!((CIRCLE_50_DIAMETER_PER_SIGMA - expected_factor).abs() < 1e-12);
        assert!((sigma - moa_to_radians(moa) / expected_factor).abs() < 1e-15);
    }

    #[test]
    fn quadrature_combines_terms_as_root_sum_of_squares() {
        // Classic 3-4-5 right triangle: 3 MOA ⊕ 4 MOA = 5 MOA.
        let combined = total_sigma_rad(3.0, 4.0, ShooterModifiers::with_moving(1.0));
        let expected = moa_to_sigma_rad(5.0);
        assert!((combined - expected).abs() < 1e-15);

        // Shooter modifier scales only the shooter term, not the mechanical weapon term.
        let scaled = total_sigma_rad(6.0, 4.0, ShooterModifiers::with_moving(2.0));
        assert!((scaled - moa_to_sigma_rad(10.0)).abs() < 1e-15);
    }

    #[test]
    fn box_muller_draws_match_50_percent_circle_and_are_deterministic() {
        let mut rng_a = 123_456_789_u64;
        let mut rng_b = 123_456_789_u64;
        let moa = 100.0;
        let sigma = moa_to_sigma_rad(moa);
        let radius = moa_to_radians(moa) * 0.5;
        let trials = 10_000usize;
        let mut inside = 0usize;
        for _ in 0..trials {
            let (eh, ev) = sample_angular_error(&mut rng_a, sigma);
            let pair_b = sample_angular_error(&mut rng_b, sigma);
            assert_eq!((eh, ev), pair_b);
            if eh.hypot(ev) <= radius {
                inside += 1;
            }
        }
        let share = inside as f64 / trials as f64;
        assert!(
            (share - 0.5).abs() < 0.02,
            "expected ~50% of shots inside catalog MOA circle, got {:.2}%",
            share * 100.0
        );
    }
}
