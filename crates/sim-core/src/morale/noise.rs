//! Physical combat noise and voice attenuation under fire (ADR 0021 Part A).
//!
//! Invariants:
//! - Noise comes strictly from physical combat events (shot origins, shot impacts, and grenade
//!   blasts) — zero unseen-enemy reads and zero RNG.
//! - Each shot contributes at most the larger of its origin or impact noise to any single unit.
//! - When `local_noise == 0.0`, `effective_voice_range(a, b)` equals `a.def.voice_range.min(b.def.voice_range)`
//!   exactly, preserving quiet-battle behavior bit-for-bit.

use crate::{
    definitions::STEP,
    spatial::SpatialGrid,
    types::{ImpactKind, Point},
    unit::Unit,
};

// Provisional acoustic constants (ADR 0021 §1–§2).
pub(crate) const NOISE_RADIUS_M: f64 = 40.0;
pub(crate) const SHOT_ORIGIN_NOISE: f64 = 12.0;
pub(crate) const SHOT_IMPACT_NOISE: f64 = 8.0;
pub(crate) const BLAST_NOISE_RADIUS_M: f64 = 60.0;
pub(crate) const BLAST_NOISE: f64 = 40.0;
pub(crate) const NOISE_DECAY_PER_SECOND: f64 = 20.0;
pub(crate) const MAX_VOICE_ATTENUATION: f64 = 0.65;

/// Effective voice communication range between two units, attenuated by the louder of their
/// local physical combat noise levels (ADR 0021 §2).
#[inline]
pub(crate) fn effective_voice_range(a: &Unit, b: &Unit) -> f64 {
    attenuated_voice_range(
        a.def.voice_range.min(b.def.voice_range),
        a.local_noise.max(b.local_noise),
    )
}

/// A `base` voice range attenuated by combat `noise` (`0..=100`), as `effective_voice_range`
/// does for two soldiers; used where one side's voice and noise were recorded earlier.
pub(crate) fn attenuated_voice_range(base: f64, noise: f64) -> f64 {
    let noise = noise.clamp(0.0, 100.0);
    base * (1.0 - MAX_VOICE_ATTENUATION * (noise / 100.0))
}

/// Decays every unit's transient combat noise by one simulation tick (`STEP = 0.05 s`).
pub(crate) fn decay(units: &mut [Unit]) {
    let step_decay = NOISE_DECAY_PER_SECOND * STEP;
    for u in units {
        if u.local_noise > 0.0 {
            u.local_noise = (u.local_noise - step_decay).max(0.0);
        }
    }
}

/// Records physical acoustic noise from one fired shot's origin and impact point.
/// Each present unit within `NOISE_RADIUS_M` receives the larger of its origin or impact noise.
pub(crate) fn record_shot(
    units: &mut [Unit],
    spatial: &SpatialGrid,
    origin: Point,
    impact: Point,
    impact_kind: ImpactKind,
    scratch: &mut Vec<(usize, f64)>,
) {
    scratch.clear();
    spatial.query_radius(origin, NOISE_RADIUS_M, |entry| {
        let d = entry.position.distance(origin);
        if d < NOISE_RADIUS_M {
            merge_max(
                scratch,
                entry.index(),
                SHOT_ORIGIN_NOISE * (1.0 - d / NOISE_RADIUS_M),
            );
        }
    });
    if impact_kind != ImpactKind::MaxRange {
        spatial.query_radius(impact, NOISE_RADIUS_M, |entry| {
            let d = entry.position.distance(impact);
            if d < NOISE_RADIUS_M {
                merge_max(
                    scratch,
                    entry.index(),
                    SHOT_IMPACT_NOISE * (1.0 - d / NOISE_RADIUS_M),
                );
            }
        });
    }
    apply(units, scratch);
}

/// Records physical acoustic noise from a grenade blast at `landing`.
pub(crate) fn record_blast(
    units: &mut [Unit],
    spatial: &SpatialGrid,
    landing: Point,
    scratch: &mut Vec<(usize, f64)>,
) {
    scratch.clear();
    spatial.query_radius(landing, BLAST_NOISE_RADIUS_M, |entry| {
        let d = entry.position.distance(landing);
        if d < BLAST_NOISE_RADIUS_M {
            merge_max(
                scratch,
                entry.index(),
                BLAST_NOISE * (1.0 - d / BLAST_NOISE_RADIUS_M),
            );
        }
    });
    apply(units, scratch);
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
        if amount > 0.0 {
            units[idx].local_noise = (units[idx].local_noise + amount).min(100.0);
        }
    }
}
