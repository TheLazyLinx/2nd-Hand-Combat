//! Emplaced heavy machine gun target selection: ordered beaten zones (with friendly-fire
//! compliance) and direct fire on observed enemies inside the traverse arc (ADR 0022 §1, §5).
//!
//! Invariants: selection reads only the gunner's own sightings (fog-safe) and draws no
//! randomness. Self-defence priority: an observed enemy that fired on a crewman within
//! `fire_target_memory_seconds` is engaged before nearer targets, and an in-arc one overrides an
//! ordered beaten zone; otherwise the nearest aimable in-arc target is chosen, and an out-of-arc
//! target only pivots an unlocked gun. A gunner under `FireDiscipline::HoldFire` keeps the gun
//! silent until `aim::hold_fire` releases it for the crew.

use super::{crew::angle_diff, spec::UNTRAINED_DISPERSION_MULT, MountRuntime};
use crate::{
    aim::{
        self, assess_friendly_safety, evaluate_fire_compliance, hold_fire, muzzle_clear, AimTarget,
        BeatenZoneSource, FireCompliance,
    },
    dispersion, map, morale,
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

pub(super) enum BurstTarget {
    Unit { target_idx: usize, aim_height: f64 },
    BeatenZone { center: Point, radius: f64 },
}

pub(super) enum TargetDecision {
    Fire(BurstTarget),
    PivotTo(f64),
    /// Ordered beaten zone withheld by a known friendly; resolved by the stress roll.
    DangerClose(BurstTarget),
    None,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn select_beaten_zone_target(
    mount: &MountRuntime,
    g_idx: usize,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    center: Point,
    raw_radius: f64,
    half_arc: f64,
    trained: bool,
    tick: u32,
) -> TargetDecision {
    let dist = mount.position.distance(center);
    if dist <= map::EPS || dist > mount.spec.range {
        return TargetDecision::None;
    }
    let bearing = (center.y - mount.position.y).atan2(center.x - mount.position.x);
    if angle_diff(bearing, mount.facing_rad) > half_arc {
        return TargetDecision::PivotTo(bearing);
    }
    let radius = raw_radius.clamp(aim::MIN_BEATEN_RADIUS_M, aim::MAX_BEATEN_RADIUS_M);
    let gunner = &units[g_idx];
    let target = AimTarget::BeatenZone {
        center,
        radius,
        source: BeatenZoneSource::Order,
    };
    if !muzzle_clear(terrain, mount.position, gunner.def, center) {
        return TargetDecision::None;
    }
    let mut mods = morale::shooter_modifiers(gunner, 1.0, tick);
    if !trained {
        mods.equipment *= UNTRAINED_DISPERSION_MULT;
    }
    let sigma_rad =
        dispersion::total_sigma_rad(mount.spec.dispersion_moa, gunner.def.marksmanship_moa, mods);
    let safety = assess_friendly_safety(
        gunner, g_idx, units, spatial, terrain, center, radius, sigma_rad,
    );
    match evaluate_fire_compliance(gunner, target, true, safety) {
        FireCompliance::Allow => TargetDecision::Fire(BurstTarget::BeatenZone { center, radius }),
        FireCompliance::Withhold(
            aim::WithholdReason::FriendlyInZone | aim::WithholdReason::FriendlyInCorridor,
        ) => TargetDecision::DangerClose(BurstTarget::BeatenZone { center, radius }),
        FireCompliance::Withhold(_) => TargetDecision::None,
    }
}

/// True when unit `id` is this gun's gunner or one of its crew.
pub(super) fn is_crew_id(mount: &MountRuntime, g_idx: usize, units: &[Unit], id: u32) -> bool {
    units[g_idx].placement.id == id || mount.crew.iter().any(|&c| units[c].placement.id == id)
}

/// True when the gunner's `FireDiscipline::HoldFire` keeps the gun silent this tick.
pub(super) fn holding_fire(
    mount: &MountRuntime,
    g_idx: usize,
    units: &[Unit],
    observed: &[Sighting],
    tick: u32,
) -> bool {
    units[g_idx].doctrine.fire_discipline == FireDiscipline::HoldFire
        && !hold_fire::released(
            mount.position,
            |id| is_crew_id(mount, g_idx, units, id),
            units,
            observed,
            tick,
        )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn select_direct_target(
    mount: &MountRuntime,
    g_idx: usize,
    units: &[Unit],
    terrain: Terrain<'_>,
    observed: &[Sighting],
    half_arc: f64,
    tick: u32,
    threats_only: bool,
) -> TargetDecision {
    let gunner = &units[g_idx];
    let max_range = mount.spec.range;
    // Self-defence: the enemy recently fired on the gunner or a crewman.
    let engaging_crew =
        |t: &Unit| hold_fire::fired_on(t, |id| is_crew_id(mount, g_idx, units, id), tick);
    let mut fallback: Option<BurstTarget> = None;
    let mut pivot: Option<f64> = None;
    let mut threat_pivot: Option<f64> = None;

    // `observed` is nearest-first: the first aimable in-arc threat wins outright, else the
    // nearest aimable in-arc target. Line-of-fire rays are only cast where they can matter.
    for &s in observed {
        let j = s.index;
        let target = &units[j];
        let dist = mount.position.distance(target.nav.position);
        if dist > max_range || dist <= map::EPS {
            continue;
        }
        let threat = engaging_crew(target);
        if !threat && (threats_only || fallback.is_some()) {
            continue;
        }
        let bearing = (target.nav.position.y - mount.position.y)
            .atan2(target.nav.position.x - mount.position.x);
        let in_arc = angle_diff(bearing, mount.facing_rad) <= half_arc;
        let useful = in_arc
            || (fallback.is_none()
                && ((threat && threat_pivot.is_none()) || (!threat && pivot.is_none())));
        if !useful {
            continue;
        }
        let revealed = tick < target.combat.revealed_until;
        let Some(aim_height) = map::shot_aim_height_t(
            terrain,
            mount.position,
            target.nav.position,
            gunner.def,
            target.def,
            revealed,
        ) else {
            continue;
        };
        if in_arc {
            let chosen = BurstTarget::Unit {
                target_idx: j,
                aim_height,
            };
            if threat {
                return TargetDecision::Fire(chosen);
            }
            fallback = Some(chosen);
        } else if threat {
            threat_pivot.get_or_insert(bearing);
        } else {
            pivot.get_or_insert(bearing);
        }
    }

    if let Some(chosen) = fallback {
        return TargetDecision::Fire(chosen);
    }
    if mount.locked_facing || threats_only {
        return TargetDecision::None;
    }
    match threat_pivot.or(pivot) {
        Some(b) => TargetDecision::PivotTo(b),
        None => TargetDecision::None,
    }
}

#[cfg(test)]
#[path = "targeting_tests.rs"]
mod tests;
