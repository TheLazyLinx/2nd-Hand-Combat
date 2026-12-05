//! Fire target selection, ground/beaten-zone sampling, and shot execution (ADR 0019).
//!
//! Invariants:
//! - Zero unseen-enemy leaks: `BeatenZoneSource::SuspectedContact` reads only the shooter's own
//!   `PerceptionMemory` (`ThreatMemory`), never live positions of unseen enemies.
//! - Direct `AimTarget::Unit` fire keeps the exact Phase 21a target-selection order, RNG draws,
//!   and cooldown math so reference doctrine fingerprints stay bit-identical.
//! - Friendly-fire safety and muzzle obstruction live in `safety.rs` and run before beaten-zone
//!   fire commits.

mod safety;

#[cfg(test)]
mod tests;

pub(crate) use safety::{
    assess_friendly_safety, evaluate_fire_compliance, muzzle_clear, FireCompliance, FriendlySafety,
    WithholdReason, BEATEN_ZONE_AIM_HEIGHT_M,
};

use crate::{
    ballistics::{self, NearMiss, ShotParams},
    definitions::{WeaponSpec, REVEAL_TICKS, STEP, TUNING},
    dispersion, map,
    morale::{self, events::SuppressionPads},
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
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
    /// Existing direct aimed fire at a currently observed hostile unit.
    Unit { target_idx: usize, aim_height: f64 },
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

pub(crate) struct FireRequest {
    pub shooter_idx: usize,
    pub entry_id: u32,
    pub target: AimTarget,
    pub moving_multiplier: f64,
    pub weapon: &'static WeaponSpec,
    /// True when firing under leaderless/out-of-voice `Initiative::Low` degraded self-defence
    /// (ADR 0018 §4): applies `LOW_INIT_COOLDOWN_MULTIPLIER` (1.5x).
    pub degraded_self_defense: bool,
}

pub(crate) struct FireContext<'a> {
    pub units: &'a mut [Unit],
    pub spatial: &'a SpatialGrid,
    pub terrain: Terrain<'a>,
    pub rng: &'a mut u64,
    pub tick: u32,
    pub pads: SuppressionPads,
    pub near_misses: &'a mut Vec<NearMiss>,
    pub suppression_scratch: &'a mut Vec<(usize, f64)>,
    pub hits: &'a mut Vec<crate::wounds::IncomingHit>,
    pub impacts: &'a mut Vec<ImpactEvent>,
}

/// Chooses a fire target for a weapon-ready soldier: explicit beaten-zone order first, then
/// direct observed enemy (when `can_attack_direct`), then opportunistic suspected-contact fire.
pub(crate) fn select_fire(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    can_attack_direct: bool,
    degraded_self_defense: bool,
) -> Option<AimTarget> {
    select_fire_with_compliance(
        ctx,
        weapon,
        moving_multiplier,
        can_attack_direct,
        degraded_self_defense,
    )
    .0
}

pub(crate) fn select_fire_with_compliance(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    can_attack_direct: bool,
    degraded_self_defense: bool,
) -> (Option<AimTarget>, Option<WithholdReason>) {
    if !degraded_self_defense {
        if let Some((center, raw_radius)) = ctx.unit.combat.beaten_zone_order {
            let dist = ctx.unit.nav.position.distance(center);
            if dist <= map::EPS || dist > weapon.range {
                return (None, None);
            }
            let target = AimTarget::BeatenZone {
                center,
                radius: raw_radius.clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M),
                source: BeatenZoneSource::Order,
            };
            return match check_beaten_zone(ctx, weapon, moving_multiplier, target) {
                FireCompliance::Allow => (Some(target), None),
                FireCompliance::Withhold(reason) => (None, Some(reason)),
            };
        }
    }
    if !can_attack_direct {
        return (None, None);
    }
    let range_cap = if degraded_self_defense {
        weapon
            .range
            .min(crate::formations::LOW_INIT_SELF_DEFENSE_RANGE_M)
    } else {
        weapon.range
    };
    if let Some(direct) = select_direct_target(ctx, range_cap) {
        return (Some(direct), None);
    }
    if !degraded_self_defense && ctx.unit.doctrine.fire_at_suspected {
        return (
            select_suspected_target(ctx, weapon, moving_multiplier),
            None,
        );
    }
    (None, None)
}

/// Direct-fire target selection across `ctx.observed` with `maxShootersPerTarget` spread.
fn select_direct_target(ctx: &AimContext<'_>, max_range: f64) -> Option<AimTarget> {
    let u = ctx.unit;
    let limit = u.doctrine.max_shooters_per_target;
    let mut saturated: Option<AimTarget> = None;
    for &s in ctx.observed {
        let j = s.index;
        let target = &ctx.units[j];
        if u.nav.position.distance(s.position) > max_range {
            // `ctx.observed` is sorted by ascending observed distance (then unit ID).
            break;
        }
        let revealed = ctx.tick < target.combat.revealed_until;
        if !s.fresh {
            let spot = u.def.spotting_range * target.def.conspicuity;
            let live_dist = u.nav.position.distance(target.nav.position);
            if live_dist > max_range
                || live_dist > spot + 1e-6
                || !map::detectable_t(
                    ctx.terrain,
                    u.nav.position,
                    target.nav.position,
                    u.def,
                    target.def,
                    revealed,
                )
            {
                continue;
            }
        }
        if let Some(aim_height) = map::shot_aim_height_t(
            ctx.terrain,
            u.nav.position,
            target.nav.position,
            u.def,
            target.def,
            revealed,
        ) {
            let candidate = AimTarget::Unit {
                target_idx: j,
                aim_height,
            };
            if limit == 0 || shooters_on(ctx, j) < limit {
                return Some(candidate);
            }
            saturated.get_or_insert(candidate);
        }
    }
    saturated
}

/// Friends within voice range who fired at unit `j` within `fire_target_memory_seconds`, read
/// from friendly state before this tick's fire (simultaneous resolution is kept).
fn shooters_on(ctx: &AimContext<'_>, j: usize) -> u32 {
    let u = ctx.unit;
    let target_id = ctx.units[j].placement.id;
    let window = (TUNING.fire_target_memory_seconds / STEP).round() as u32;
    let (pos, faction, radius) = (u.nav.position, u.placement.faction, u.def.voice_range);
    let mut n = 0;
    ctx.spatial
        .query_ally_radius(pos, radius, faction, |entry| {
            let friend = &ctx.units[entry.index()];
            if entry.faction == faction
                && friend.placement.id != u.placement.id
                && entry.position.distance(pos)
                    <= morale::noise::effective_voice_range(u, friend) + 1e-9
                && friend.can_act()
                && friend
                    .combat
                    .fire_target
                    .is_some_and(|(id, t)| id == target_id && ctx.tick.saturating_sub(t) <= window)
            {
                n += 1;
            }
        });
    n
}

/// Opportunistic beaten-zone target from the shooter's own primary `ThreatMemory` (ADR 0019 §3).
fn select_suspected_target(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
) -> Option<AimTarget> {
    let u = ctx.unit;
    if crate::magazine::rounds_available(u) <= SUSPECTED_AMMO_RESERVE {
        return None;
    }
    let mem = u.perception.primary()?;
    let age_ticks = ctx.tick.saturating_sub(mem.tick);
    if age_ticks > TUNING.memory_expiry_ticks
        || age_ticks as f64 * STEP > SUSPECTED_FIRE_MAX_AGE_SECONDS + 1e-9
    {
        return None;
    }
    let dist = u.nav.position.distance(mem.position);
    let max_dist = u.effective_engagement_distance();
    if dist <= map::EPS || dist > max_dist {
        return None;
    }
    let radius = SUSPECTED_BASE_RADIUS_M
        .max(mem.error_radius)
        .clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M);
    let target = AimTarget::BeatenZone {
        center: mem.position,
        radius,
        source: BeatenZoneSource::SuspectedContact,
    };
    match check_beaten_zone(ctx, weapon, moving_multiplier, target) {
        FireCompliance::Allow => Some(target),
        FireCompliance::Withhold(_) => None,
    }
}

fn check_beaten_zone(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    target: AimTarget,
) -> FireCompliance {
    let AimTarget::BeatenZone { center, radius, .. } = target else {
        return FireCompliance::Allow;
    };
    let muzzle_ok = muzzle_clear(ctx.terrain, ctx.unit.nav.position, ctx.unit.def, center);
    if !muzzle_ok {
        return evaluate_fire_compliance(ctx.unit, target, false, FriendlySafety::Clear);
    }
    let sigma_rad = dispersion::total_sigma_rad(
        weapon.dispersion_moa,
        ctx.unit.def.marksmanship_moa,
        morale::shooter_modifiers(ctx.unit, moving_multiplier, ctx.tick),
    );
    let safety = assess_friendly_safety(
        ctx.unit,
        ctx.unit_idx,
        ctx.units,
        ctx.spatial,
        ctx.terrain,
        center,
        radius,
        sigma_rad,
    );
    evaluate_fire_compliance(ctx.unit, target, true, safety)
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
    let cooldown_ticks = match req.target {
        AimTarget::Unit { target_idx, .. } => {
            ctx.units[i].combat.fire_target = Some((ctx.units[target_idx].placement.id, ctx.tick));
            // `cooldown_multiplier` is exactly 1.0 without morale (legacy-identical ticks).
            if req.degraded_self_defense {
                (req.weapon.cooldown
                    * crate::formations::LOW_INIT_COOLDOWN_MULTIPLIER
                    * morale::cooldown_multiplier(&ctx.units[i])
                    / STEP) as u32
            } else {
                (req.weapon.cooldown * morale::cooldown_multiplier(&ctx.units[i]) / STEP) as u32
            }
        }
        AimTarget::BeatenZone {
            source: BeatenZoneSource::Order,
            ..
        } => {
            ctx.units[i].combat.fire_target = None;
            (req.weapon.cooldown * morale::cooldown_multiplier(&ctx.units[i]) / STEP) as u32
        }
        AimTarget::BeatenZone {
            source: BeatenZoneSource::SuspectedContact,
            ..
        } => {
            ctx.units[i].combat.fire_target = None;
            (req.weapon.cooldown
                * SUSPECTED_COOLDOWN_MULTIPLIER
                * morale::cooldown_multiplier(&ctx.units[i])
                / STEP) as u32
        }
    };
    ctx.units[i]
        .combat
        .set_weapon_cooldown(req.entry_id, cooldown_ticks);
    ctx.units[i].combat.revealed_until = ctx.tick + REVEAL_TICKS;
    let sigma_rad = dispersion::total_sigma_rad(
        req.weapon.dispersion_moa,
        ctx.units[i].def.marksmanship_moa,
        morale::shooter_modifiers(&ctx.units[i], req.moving_multiplier, ctx.tick),
    );
    let (aim_pos, aim_height) = match req.target {
        AimTarget::Unit {
            target_idx,
            aim_height,
        } => (ctx.units[target_idx].nav.position, aim_height),
        AimTarget::BeatenZone { center, radius, .. } => (
            sample_beaten_zone(ctx.terrain.map, center, radius, ctx.rng),
            BEATEN_ZONE_AIM_HEIGHT_M,
        ),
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
        },
        ctx.rng,
        ctx.near_misses,
    );
    let shooter_pos = ctx.units[i].nav.position;
    if ctx.pads.shot > 0.0 {
        morale::events::record_shot(
            ctx.units,
            ctx.spatial,
            ctx.terrain,
            i,
            &trace,
            ctx.near_misses,
            ctx.pads.shot,
            ctx.suppression_scratch,
        );
    }
    morale::noise::record_shot(
        ctx.units,
        ctx.spatial,
        shooter_pos,
        trace.impact,
        trace.kind,
        ctx.suppression_scratch,
    );
    let (hit_unit_id, friendly_fire) = if let Some(victim_idx) = trace.hit_unit_idx {
        ctx.hits.push(crate::wounds::IncomingHit {
            target_idx: victim_idx,
            damage: req.weapon.damage,
            source: crate::wounds::HitSource::Shot,
            hit_height_above_ground: trace.hit_height_above_ground,
        });
        (
            Some(ctx.units[victim_idx].placement.id),
            !is_hostile(
                ctx.units[i].placement.faction,
                ctx.units[victim_idx].placement.faction,
            ),
        )
    } else {
        (None, false)
    };
    ctx.impacts.push(ImpactEvent {
        tick: ctx.tick,
        shooter_id: ctx.units[i].placement.id,
        source: ImpactSource::Shot,
        origin: Some(ctx.units[i].nav.position),
        impact: trace.impact,
        kind: trace.kind,
        hit_unit_id,
        friendly_fire,
    });
}
