//! Area fire (ADR 0019): the opportunistic beaten zone on a suspected contact, and the muzzle and
//! friendly-safety check every beaten zone passes before it is chosen.

use super::{
    assess_friendly_safety, evaluate_fire_compliance, muzzle_clear, timing, AimContext, AimTarget,
    BeatenZoneSource, FireCompliance, FriendlySafety, MAX_BEATEN_RADIUS_M, MIN_BEATEN_RADIUS_M,
    SUSPECTED_AMMO_RESERVE, SUSPECTED_BASE_RADIUS_M, SUSPECTED_FIRE_MAX_AGE_SECONDS,
};
use crate::{
    definitions::{WeaponSpec, STEP, TUNING},
    dispersion, map, morale,
};

/// Opportunistic beaten-zone target from the shooter's own primary `ThreatMemory` (ADR 0019 §3),
/// or, failing that, from his own freshest cue with the base radius.
pub(super) fn select_suspected_target(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
) -> Option<AimTarget> {
    let u = ctx.unit;
    if crate::magazine::rounds_available(u) <= SUSPECTED_AMMO_RESERVE {
        return None;
    }
    let max_dist = u.effective_engagement_distance();
    let usable = |position: crate::types::Point, tick: u32| {
        let age_ticks = ctx.tick.saturating_sub(tick);
        let dist = u.nav.position.distance(position);
        age_ticks <= TUNING.memory_expiry_ticks
            && age_ticks as f64 * STEP <= SUSPECTED_FIRE_MAX_AGE_SECONDS + 1e-9
            && dist > map::EPS
            && dist <= max_dist
    };
    let (center, error_radius) = match u.perception.primary() {
        Some(mem) if usable(mem.judged, mem.tick) => (mem.judged, mem.error_radius),
        _ => {
            let cue = u.perception.cue.filter(|c| usable(c.position, c.tick))?;
            (cue.position, 0.0)
        }
    };
    let radius = SUSPECTED_BASE_RADIUS_M
        .max(error_radius)
        .clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M);
    let target = AimTarget::BeatenZone {
        center,
        radius,
        source: BeatenZoneSource::SuspectedContact,
    };
    match check_beaten_zone(ctx, weapon, moving_multiplier, target) {
        FireCompliance::Allow => Some(target),
        FireCompliance::Withhold(_) => None,
    }
}

/// Whether `ctx.unit` may fire on beaten zone `target`: a clear muzzle and no known friend in the
/// zone or on the way to it (ADR 0019 §4).
pub(super) fn check_beaten_zone(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    target: AimTarget,
) -> FireCompliance {
    let AimTarget::BeatenZone { center, radius, .. } = target else {
        return FireCompliance::Allow;
    };
    let muzzle_ok = muzzle_clear(ctx.terrain, ctx.unit.nav.position, ctx.unit.body(), center);
    if !muzzle_ok {
        return evaluate_fire_compliance(ctx.unit, target, false, FriendlySafety::Clear);
    }
    // An aim-skilled soldier gives a beaten zone the short zone aim (ADR 0026 §1).
    let shooter_moa = ctx
        .unit
        .def
        .aim
        .map_or(ctx.unit.def.marksmanship_moa, |skill| {
            timing::shooter_moa(skill, weapon, timing::RAPID_AIM_SECONDS)
        });
    let sigma_rad = dispersion::total_sigma_rad(
        weapon.dispersion_moa,
        shooter_moa,
        morale::shooter_modifiers(ctx.unit, moving_multiplier, ctx.tick),
    );
    let safety = assess_friendly_safety(
        ctx.unit,
        ctx.unit_idx,
        ctx.world(),
        center,
        radius,
        sigma_rad,
    );
    evaluate_fire_compliance(ctx.unit, target, true, safety)
}
