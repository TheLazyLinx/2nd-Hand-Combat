//! A soldier's current body geometry (ADR 0027): his posture spec lowered by a crouch.
//!
//! Every sight, shot, exposure, hit-zone, and collision query reads heights from a `Body`, never
//! from a posture spec directly, so a soldier crouched to fit his cover is seen and hit at the
//! height he really shows.
//!
//! Invariants:
//! - `crouch` is in metres, `>= 0`, and below the posture's eye height.
//! - With a zero crouch every height is the posture spec's own value, bit for bit.
//! - Crouching lowers eye and muzzle by the crouch and shortens the body cylinder by it; the
//!   three target sample heights scale with the shorter body.

use crate::definitions::UnitSpec;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Body {
    /// The posture spec (standing, kneeling, or prone) the body is lowered from.
    pub spec: &'static UnitSpec,
    /// Metres the body is lowered from the posture.
    pub crouch: f64,
}

impl Body {
    /// The posture exactly as specified, with no crouch.
    #[inline]
    pub(crate) const fn upright(spec: &'static UnitSpec) -> Self {
        Self { spec, crouch: 0.0 }
    }

    #[inline]
    pub(crate) fn eye_height(self) -> f64 {
        self.spec.eye_height - self.crouch
    }

    #[inline]
    pub(crate) fn muzzle_height(self) -> f64 {
        self.spec.muzzle_height - self.crouch
    }

    #[inline]
    pub(crate) fn body_height(self) -> f64 {
        self.spec.body_height - self.crouch
    }

    /// Low, middle, and high target sample heights over the (possibly shortened) body.
    #[inline]
    pub(crate) fn target_heights(self) -> [f64; 3] {
        let th = self.spec.target_heights;
        if self.crouch == 0.0 {
            return th;
        }
        let scale = self.body_height() / self.spec.body_height;
        [th[0] * scale, th[1] * scale, th[2] * scale]
    }

    #[inline]
    pub(crate) fn body_radius(self) -> f64 {
        self.spec.body_radius
    }

    #[inline]
    pub(crate) fn spotting_range(self) -> f64 {
        self.spec.spotting_range
    }

    #[inline]
    pub(crate) fn conspicuity(self) -> f64 {
        self.spec.conspicuity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::unit_spec;

    #[test]
    fn zero_crouch_reads_the_posture_spec_exactly() {
        let spec = unit_spec("fr-infantry-1914").expect("1914 infantry");
        let body = Body::upright(spec);
        assert_eq!(body.eye_height(), spec.eye_height);
        assert_eq!(body.muzzle_height(), spec.muzzle_height);
        assert_eq!(body.body_height(), spec.body_height);
        assert_eq!(body.target_heights(), spec.target_heights);
    }

    #[test]
    fn crouching_lowers_eye_and_muzzle_and_shortens_the_body() {
        let spec = unit_spec("fr-infantry-1914").expect("1914 infantry");
        let body = Body { spec, crouch: 0.35 };
        assert!((body.eye_height() - (spec.eye_height - 0.35)).abs() < 1e-12);
        assert!((body.muzzle_height() - (spec.muzzle_height - 0.35)).abs() < 1e-12);
        assert!((body.body_height() - (spec.body_height - 0.35)).abs() < 1e-12);
        let th = body.target_heights();
        assert!(th[2] < spec.target_heights[2] && th[2] < body.body_height());
        let ratio = body.body_height() / spec.body_height;
        assert!((th[1] - spec.target_heights[1] * ratio).abs() < 1e-12);
    }
}
