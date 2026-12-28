//! Fire target selection, ground/beaten-zone sampling, and shot execution (ADR 0019).
//!
//! Invariants:
//! - Zero unseen-enemy leaks: `BeatenZoneSource::SuspectedContact` reads only the shooter's own
//!   `PerceptionMemory` (`ThreatMemory`), never live positions of unseen enemies.
//! - Direct `AimTarget::Unit` fire keeps the exact legacy target-selection order, RNG draws,
//!   and cooldown math so reference doctrine fingerprints stay bit-identical.
//! - Friendly-fire safety and muzzle obstruction live in `safety.rs` and run before beaten-zone
//!   fire commits. Direct fire only needs its first metres clear of friends.

mod area;
mod blind;
mod condition;
pub(crate) mod hold_fire;
pub(crate) mod laid;
mod round;
mod safety;
mod select;
mod state;
pub(crate) mod timing;

pub(crate) use blind::BlindFire;
pub(crate) use round::FireContext;
#[cfg(test)]
pub(crate) use select::select_fire;
pub(crate) use select::select_fire_with_compliance;
pub(crate) use select::AIM_HOLD_SECONDS;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod muzzle_friend_tests;

#[cfg(test)]
mod friends_on_line_tests;

#[cfg(test)]
#[path = "spread_tests.rs"]
mod spread_tests;

#[cfg(test)]
#[path = "observed_aim_tests.rs"]
mod observed_aim_tests;

#[cfg(test)]
pub(crate) use safety::MAX_SIDE_STEP_M;
pub(crate) use safety::{
    assess_friendly_safety, evaluate_fire_compliance, is_known_friendly, muzzle_clear,
    muzzle_clear_from, way_past_friend, FireCompliance, FriendlySafety, WithholdReason,
    BEATEN_ZONE_AIM_HEIGHT_M, FRIENDLY_ZONE_MARGIN_M,
};

use crate::{
    ballistics::{self, ShotParams},
    definitions::{WeaponSpec, REVEAL_TICKS, STEP},
    dispersion, morale,
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
    world::WorldView,
};
use std::f64::consts::PI;

// Provisional constants (ADR 0019 §2–§3).
pub(crate) const MIN_BEATEN_RADIUS_M: f64 = 0.5;
pub(crate) const MAX_BEATEN_RADIUS_M: f64 = 25.0;
pub(crate) const SUSPECTED_BASE_RADIUS_M: f64 = 2.0;
pub(crate) const SUSPECTED_FIRE_MAX_AGE_SECONDS: f64 = 6.0;
pub(crate) const SUSPECTED_AMMO_RESERVE: u32 = 20;
pub(crate) const SUSPECTED_COOLDOWN_MULTIPLIER: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BeatenZoneSource {
    /// Explicit Officer Mode "Fire on Beaten Zone" order (ADR 0021) or group volley sector.
    Order,
    /// Opportunistic fire at a shooter's own unexpired Seen/Reported ThreatMemory.
    SuspectedContact,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AimTarget {
    /// Direct aimed fire at a hostile unit the shooter observes; `exposed` is the open share of
    /// its body samples (ADR 0026 line-up and aim). `aim_pos` and `body` are what he observed:
    /// the man's live position and posture on a fresh sighting, and the sampled ones on a held
    /// far sighting (`fresh` false), which he aims at without tracking where the man has gone
    /// since (ADR 0016). The round is still traced against the real bodies and terrain.
    Unit {
        target_idx: usize,
        aim_pos: Point,
        body: crate::unit::Body,
        fresh: bool,
        aim_height: f64,
        exposed: f64,
        /// The shooter's relative error in judging his range (`recognition.rs`): his sights and
        /// hold are set for `(1 + range_error)` times the true range.
        range_error: f64,
        /// Tick since which the shooter has had him in view without a break: a man only just
        /// shown is a fleeting target (`timing.rs`, the hurried shot).
        in_view_since: u32,
    },
    /// Area/ground/hedgerow fire swept across a world-space disk.
    BeatenZone {
        center: Point,
        radius: f64,
        source: BeatenZoneSource,
    },
}

pub(crate) struct AimContext<'a> {
    pub unit_idx: usize,
    pub unit: &'a Unit,
    pub units: &'a [Unit],
    pub spatial: &'a SpatialGrid,
    pub terrain: Terrain<'a>,
    pub tick: u32,
    pub observed: &'a [Sighting],
}

impl<'a> AimContext<'a> {
    fn world(&self) -> WorldView<'a> {
        WorldView {
            units: self.units,
            spatial: self.spatial,
            terrain: self.terrain,
            tick: self.tick,
        }
    }
}

pub(crate) struct FireRequest {
    pub shooter_idx: usize,
    pub entry_id: u32,
    pub target: AimTarget,
    pub moving_multiplier: f64,
    pub weapon: &'static WeaponSpec,
    /// True when firing under leaderless/out-of-voice `Initiative::Low` degraded self-defence
    /// (ADR 0018 §4): applies `LOW_INIT_COOLDOWN_MULTIPLIER` (1.5x).
    pub degraded_self_defense: bool,
    /// Seconds aimed (ADR 0026 §1); `None` for an unaimed shot (legacy soldiers, point-blank).
    pub aim_seconds: Option<f64>,
}

/// Uniform deterministic point inside `(center, clamped_radius)`, clamped inside map bounds.
pub(crate) fn sample_beaten_zone(
    map: &ArenaMap,
    center: Point,
    radius: f64,
    rng: &mut u64,
) -> Point {
    let r = radius.clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M);
    let angle = 2.0 * PI * dispersion::next_uniform(rng);
    let dist = r * dispersion::next_uniform(rng).sqrt();
    let (sin_a, cos_a) = angle.sin_cos();
    let max_x = (map.width as f64 - 0.05).max(0.05);
    let max_y = (map.height as f64 - 0.05).max(0.05);
    Point {
        x: (center.x + dist * cos_a).clamp(0.05, max_x),
        y: (center.y + dist * sin_a).clamp(0.05, max_y),
    }
}

/// Whole ticks in a weapon cycle of `seconds`. The margin keeps a cycle of an exact number of ticks
/// whole: 1.2 s divided by the step comes out a hair under 24.
fn cycle_ticks(seconds: f64) -> u32 {
    (seconds / STEP + 1e-9) as u32
}

/// Spends ammunition, applies cooldown and firing reveal, traces the 3D shot, records near-miss
/// suppression, accumulates simultaneous damage, and pushes an `ImpactEvent`.
pub(crate) fn execute_fire(req: FireRequest, ctx: &mut FireContext<'_>) {
    let i = req.shooter_idx;
    let applied = crate::magazine::spend_round(&mut ctx.units[i], req.entry_id, req.weapon);
    debug_assert!(
        applied.is_ok(),
        "selected ammunition should remain available: {applied:?}"
    );
    if applied.is_err() {
        return;
    }
    if crate::magazine::rounds_available(&ctx.units[i]) == 0 {
        ctx.units[i].needs_decision = true;
    }
    ctx.units[i].combat.shots += 1;
    ctx.units[i].combat.aim.fired();
    // ADR 0026 §5: an aim-skilled soldier's cycle slows with wounds, fatigue, and suppression by
    // his drill; the legacy pinned multiplier is `cooldown_multiplier` (exactly 1.0 without morale).
    let condition = if ctx.units[i].def.aim.is_some() {
        timing::cycle_multiplier(&ctx.units[i])
    } else {
        morale::cooldown_multiplier(&ctx.units[i])
    };
    let cooldown_ticks = match req.target {
        AimTarget::Unit { target_idx, .. } => {
            ctx.units[i].combat.fire_target = Some((ctx.units[target_idx].placement.id, ctx.tick));
            ctx.units[i].combat.blind_fire = None;
            if req.degraded_self_defense {
                cycle_ticks(
                    req.weapon.cooldown
                        * crate::formations::LOW_INIT_COOLDOWN_MULTIPLIER
                        * condition,
                )
            } else {
                cycle_ticks(req.weapon.cooldown * condition)
            }
        }
        AimTarget::BeatenZone {
            source: BeatenZoneSource::Order,
            ..
        } => {
            ctx.units[i].combat.fire_target = None;
            cycle_ticks(req.weapon.cooldown * condition)
        }
        AimTarget::BeatenZone {
            center,
            source: BeatenZoneSource::SuspectedContact,
            ..
        } => {
            let combat = &mut ctx.units[i].combat;
            combat.fire_target = None;
            combat.blind_fire = Some(BlindFire::after_round(combat.blind_fire, center));
            cycle_ticks(req.weapon.cooldown * SUSPECTED_COOLDOWN_MULTIPLIER * condition)
        }
    };
    ctx.units[i]
        .combat
        .set_weapon_cooldown(req.entry_id, cooldown_ticks);
    ctx.units[i].combat.revealed_until = ctx.tick + REVEAL_TICKS;
    // ADR 0026 §1: the shooter term narrows with the time he aimed; unaimed shots keep the
    // fixed rest-state spread.
    let shooter_moa = match (ctx.units[i].def.aim, req.aim_seconds) {
        (Some(skill), Some(t)) => timing::shooter_moa(skill, req.weapon, t),
        _ => ctx.units[i].def.marksmanship_moa,
    };
    let sigma_rad = dispersion::total_sigma_rad(
        req.weapon.dispersion_moa,
        shooter_moa,
        morale::shooter_modifiers(&ctx.units[i], req.moving_multiplier, ctx.tick),
    );
    let (aim_pos, aim_height) = match req.target {
        AimTarget::Unit {
            aim_pos,
            aim_height,
            ..
        } => (aim_pos, aim_height),
        AimTarget::BeatenZone { center, radius, .. } => (
            sample_beaten_zone(ctx.terrain.map, center, radius, ctx.rng),
            BEATEN_ZONE_AIM_HEIGHT_M,
        ),
    };
    let intent = crate::shot_log::ShotIntent {
        weapon_id: req.weapon.id,
        mounted: false,
        aim: match req.target {
            AimTarget::Unit { .. } => crate::shot_log::ShotAim::Direct,
            AimTarget::BeatenZone {
                source: BeatenZoneSource::Order,
                ..
            } => crate::shot_log::ShotAim::OrderedArea,
            AimTarget::BeatenZone {
                source: BeatenZoneSource::SuspectedContact,
                ..
            } => crate::shot_log::ShotAim::SuspectedArea,
        },
        target_idx: match req.target {
            AimTarget::Unit { target_idx, .. } => Some(target_idx),
            AimTarget::BeatenZone { .. } => None,
        },
        aim_point: aim_pos,
    };
    let trace = ballistics::trace_shot(
        ctx.units,
        ctx.spatial,
        ctx.terrain,
        ShotParams {
            shooter_idx: i,
            aim_pos,
            aim_height,
            max_range: req.weapon.max_range,
            sigma_rad,
            suppression_pad: ctx.pads.shot,
            ballistics: req.weapon.ballistics,
            range_factor: match req.target {
                AimTarget::Unit { range_error, .. } => 1.0 + range_error,
                AimTarget::BeatenZone { .. } => 1.0,
            },
        },
        ctx.rng,
        ctx.near_misses,
    );
    ctx.land_round(i, &trace, req.weapon.damage, intent);
}
