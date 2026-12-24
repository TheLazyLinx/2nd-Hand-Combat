//! Physical morale inputs recorded by combat (ADR 0014 §4): near misses, nearby impacts, blasts,
//! and wounds. Combat calls these after resolving each shot/blast; they only accumulate
//! `pending_*` values that the next morale stage consumes, so same-tick simultaneous resolution
//! is untouched.
//!
//! Invariant: inputs come from the round's physical path and impact points only. A suppressed
//! unit gains no threat memory and learns nothing about the shooter's position.

use crate::{
    aim::FireContext,
    ballistics::{self, ShotTrace},
    consumables, map,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::{is_hostile, ImpactKind, Point},
    unit::Unit,
};

/// Share of a round's suppression a soldier feels when his own side fired it: he knows it is not
/// meant for him (ADR 0014 §4; provisional).
pub(crate) const FRIENDLY_FELT_SHARE: f64 = 0.5;

/// Suppression pads from `MoraleSystem`; both `0.0` disables every hook (legacy battles).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SuppressionPads {
    pub shot: f64,
    pub blast: f64,
}

/// Records near-miss and nearby-impact suppression for one traced shot. Each unit receives the
/// larger of its near-miss and impact contributions for this round (never both). An impact counts
/// when he can see it land, or when it strikes an obstacle: a round smacking into the wall he
/// shelters behind is heard and felt though its face is hidden from him (ADR 0014).
pub(crate) fn record_shot(ctx: &mut FireContext<'_>, shooter_idx: usize, trace: &ShotTrace) {
    let units = &mut *ctx.units;
    let (spatial, terrain, pad) = (ctx.spatial, ctx.terrain, ctx.pads.shot);
    let near = &*ctx.near_misses;
    let scratch = &mut *ctx.suppression_scratch;
    let shooter = &units[shooter_idx];
    let (from, side) = (shooter.nav.position, shooter.placement.faction);
    scratch.clear();
    for nm in near {
        let Some(m) = units[nm.unit_idx].morale.as_ref() else {
            continue;
        };
        let r = m.spec.suppression_radius;
        if nm.distance < r {
            merge_max(
                scratch,
                nm.unit_idx,
                m.spec.near_miss_suppression
                    * felt_share(&units[nm.unit_idx], from, side)
                    * (1.0 - nm.distance / r),
            );
        }
    }
    let struck_obstacle = trace.kind == ImpactKind::Obstacle;
    spatial.query_radius(trace.impact, pad, |entry| {
        let idx = entry.index();
        if idx == shooter_idx || Some(idx) == trace.hit_unit_idx {
            return;
        }
        let u = &units[idx];
        let Some(m) = u.morale.as_ref() else {
            return;
        };
        let r = m.spec.suppression_radius;
        let d = entry.position.distance(trace.impact);
        if d >= r
            || !struck_obstacle
                && !map::visible_t(
                    terrain,
                    entry.position,
                    trace.approach,
                    u.body().eye_height(),
                    trace.approach_height.max(0.0),
                )
        {
            return;
        }
        merge_max(
            scratch,
            idx,
            m.spec.impact_suppression * felt_share(u, from, side) * (1.0 - d / r),
        );
    });
    apply(units, scratch);
}

/// Share of a round's suppression a soldier feels from a shooter of faction `side` at `from`: less
/// from his own side, and less when a gun shield stands between them.
#[inline]
fn felt_share(unit: &Unit, from: Point, side: u32) -> f64 {
    let meant = if is_hostile(unit.placement.faction, side) {
        1.0
    } else {
        FRIENDLY_FELT_SHARE
    };
    let shielded = match unit.combat.gun_shield {
        Some(plate) if plate.crossing(from, unit.nav.position).is_some() => {
            crate::mounts::Plate::FELT_SHARE
        }
        _ => 1.0,
    };
    meant * shielded
}

/// Records blast suppression for every morale-enabled unit within its spec's blast suppression
/// radius whose body the fragments can reach (the existing fragment line-of-sight rule).
pub(crate) fn record_blast(
    units: &mut [Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    landing: Point,
    pad: f64,
    scratch: &mut Vec<(usize, f64)>,
) {
    scratch.clear();
    spatial.query_radius(landing, pad, |entry| {
        let idx = entry.index();
        let u = &units[idx];
        let Some(m) = u.morale.as_ref() else {
            return;
        };
        let r = consumables::BLAST_RADIUS * m.spec.blast_suppression_radius_factor;
        let d = entry.position.distance(landing);
        if d < r && ballistics::blast_reaches(terrain, landing, entry.position, u.body()) {
            merge_max(scratch, idx, m.spec.blast_suppression * (1.0 - d / r));
        }
    });
    apply(units, scratch);
}

/// Morale loss from the unit's own wound (scaled later by discipline and resistances).
#[inline]
pub(crate) fn record_wound(unit: &mut Unit, damage: f64) {
    if let Some(m) = unit.morale.as_mut() {
        m.pending_loss += m.spec.wound_morale_per_hp * damage;
    }
}

#[inline]
fn merge_max(scratch: &mut Vec<(usize, f64)>, idx: usize, amount: f64) {
    if let Some(entry) = scratch.iter_mut().find(|(i, _)| *i == idx) {
        entry.1 = entry.1.max(amount);
    } else {
        scratch.push((idx, amount));
    }
}

fn apply(units: &mut [Unit], scratch: &[(usize, f64)]) {
    for &(idx, amount) in scratch {
        if let Some(m) = units[idx].morale.as_mut() {
            m.add_suppression(amount);
        }
    }
}
