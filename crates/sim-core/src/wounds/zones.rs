//! Physical hit-zone mapping and trauma/injury transition table (ADR 0023 §3).
//!
//! Invariants:
//! - 3D firearm hits derive `HitZone` directly from the shot's vertical impact height above ground
//!   relative to the target's active posture (`standing` vs `prone`), at zero extra raycast cost.
//! - Grenade blasts and melee strikes draw `HitZone` deterministically from the battle's seeded RNG.
//! - Every trauma roll is seeded, repeatable, and honors `WoundSpec::head_armor_factor` (0.0 in 1914).

use super::WoundSpec;
use crate::{
    dispersion,
    types::{HitZone, InjuryState},
};

/// Reference rifle damage for ADR 0023 §3 trauma scaling (`Lebel` / `Gewehr 98` / generic `rifle`).
const REF_DAMAGE: f64 = 55.0;

/// Minimum remaining condition when a hit directly drops a soldier into `Incapacitated` (WIA),
/// ensuring WIA rolls remain alive and bleeding rather than silently collapsing into instant KIA.
const MIN_INCAPACITATED_CONDITION: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HitSource {
    Shot,
    Blast,
    Melee,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct IncomingHit {
    pub target_idx: usize,
    pub damage: f64,
    pub source: HitSource,
    /// Height above ground at impact for 3D firearm shots (`None` for blast/melee).
    pub hit_height_above_ground: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TraumaOutcome {
    pub zone: HitZone,
    pub new_condition: f64,
    pub condition_loss: f64,
    pub injury: InjuryState,
    pub bleeding_rate: f64,
}

/// Maps an incoming hit to `Head`, `Torso`, or `Limb` (ADR 0023 §3).
pub(crate) fn resolve_hit_zone(
    hit: IncomingHit,
    body_height: f64,
    prone: bool,
    rng: &mut u64,
) -> HitZone {
    match hit.source {
        HitSource::Shot => {
            let Some(height) = hit.hit_height_above_ground else {
                return HitZone::Torso;
            };
            let z_frac = (height / body_height.max(1e-6)).clamp(0.0, 1.0);
            if prone {
                if z_frac >= 0.80 {
                    HitZone::Head
                } else if z_frac >= 0.25 {
                    HitZone::Torso
                } else {
                    HitZone::Limb
                }
            } else if z_frac >= 0.88 {
                HitZone::Head
            } else if z_frac >= 0.40 {
                HitZone::Torso
            } else {
                HitZone::Limb
            }
        }
        HitSource::Blast => {
            let u = dispersion::next_uniform(rng);
            if u < 0.15 {
                HitZone::Head
            } else if u < 0.65 {
                HitZone::Torso
            } else {
                HitZone::Limb
            }
        }
        HitSource::Melee => {
            let u = dispersion::next_uniform(rng);
            if u < 0.20 {
                HitZone::Head
            } else if u < 0.70 {
                HitZone::Torso
            } else {
                HitZone::Limb
            }
        }
    }
}

/// Condition loss range of one hit on `zone` at reference damage (ADR 0023 §3 table).
fn base_loss_range(zone: HitZone, armor: f64) -> (f64, f64) {
    match zone {
        HitZone::Head => (60.0 * (1.0 - 0.5 * armor), 90.0 * (1.0 - 0.5 * armor)),
        HitZone::Torso => (28.0, 46.0),
        HitZone::Limb => (18.0, 30.0),
    }
}

/// Condition loss range one hit of `damage` on `zone` rolls, before injury-state clamps.
#[cfg(test)]
pub(crate) fn condition_loss_range(zone: HitZone, damage: f64, spec: &WoundSpec) -> (f64, f64) {
    let severity = (damage / REF_DAMAGE).clamp(0.20, 2.5);
    let (lo, hi) = base_loss_range(zone, spec.head_armor_factor.clamp(0.0, 0.9));
    (lo * severity, hi * severity)
}

/// Resolves condition loss, discrete `InjuryState`, and bleeding rate for one hit (ADR 0023 §3).
pub(crate) fn resolve_trauma(
    zone: HitZone,
    damage: f64,
    current_injury: InjuryState,
    current_condition: f64,
    torso_hits: u8,
    spec: &WoundSpec,
    rng: &mut u64,
) -> TraumaOutcome {
    let severity = (damage / REF_DAMAGE).clamp(0.20, 2.5);
    let armor = spec.head_armor_factor.clamp(0.0, 0.9);
    // 1914 rifle (55 dmg) trauma table, the owner-approved middle ground (ADR 0031 §1,
    // amending ADR 0023 §3; a provisional gameplay trade-off, not a historical constant):
    // - A first Torso hit: 12% KIA / 38% WIA / 50% walking wounded, so first hits drop men
    //   noticeably often while half still stay up and keep medical care observable. A Limb hit:
    //   1% / 18% / 81%. An unhelmeted Head hit: 65% / 30% / 5% graze.
    // - Repeat hits and hits on the already wounded escalate sharply below, keeping a ~2–3×
    //   WIA:KIA ratio overall.
    // - Bleeding rates reflect battlefield minutes rather than instant 20 s exsanguination,
    //   so unstabilized WIA survive short firefights and stabilization genuinely saves lives.
    let (mut loss_lo, mut loss_hi) = base_loss_range(zone, armor);
    let (mut p_kia, mut p_wia, bleed_wia, bleed_light) = match zone {
        HitZone::Head => (0.65 * (1.0 - armor), 0.30 + 0.40 * armor * 0.65, 0.70, 0.45),
        HitZone::Torso => (0.12, 0.38, 0.35, 0.15),
        HitZone::Limb => (0.01, 0.18, 0.18, 0.08),
    };

    // Repeat torso hits and hits on already wounded soldiers escalate sharply (ADR 0023 §3).
    if zone == HitZone::Torso && torso_hits >= 1 {
        p_kia += 0.10;
        p_wia += 0.28;
    }
    if current_injury == InjuryState::LightlyWounded {
        match zone {
            HitZone::Head => {
                p_kia += 0.25;
            }
            HitZone::Torso => {
                p_kia += 0.10;
                p_wia += 0.28;
            }
            HitZone::Limb => {
                p_kia += 0.05;
                p_wia += 0.32;
            }
        }
    }

    // Low-damage hits (e.g. pistols, shrapnel grazes, small-calibre test rifles) scale down
    // instant KIA/WIA probabilities smoothly with severity instead of 1-shotting healthy soldiers.
    let kia_scale = if severity < 1.0 {
        severity * severity
    } else {
        severity
    };
    let wia_scale = if severity < 1.0 {
        severity.powf(1.5)
    } else {
        0.5 + 0.5 * severity
    };
    p_kia = (p_kia * kia_scale).clamp(0.0, 0.98);
    p_wia = (p_wia * wia_scale).clamp(0.0, (1.0 - p_kia).max(0.0));
    loss_lo *= severity;
    loss_hi *= severity;

    let u_loss = dispersion::next_uniform(rng);
    let raw_loss = (loss_lo + (loss_hi - loss_lo) * u_loss).min(100.0);
    let u_state = dispersion::next_uniform(rng);

    let mut injury = if u_state < p_kia {
        InjuryState::Killed
    } else if u_state < p_kia + p_wia {
        InjuryState::Incapacitated
    } else {
        InjuryState::LightlyWounded
    };

    // An already incapacitated soldier cannot downgrade to walking wounded.
    if current_injury == InjuryState::Incapacitated && injury == InjuryState::LightlyWounded {
        injury = InjuryState::Incapacitated;
    }

    let raw_remaining = current_condition - raw_loss;
    let new_condition = match injury {
        InjuryState::Killed => 0.0,
        InjuryState::Incapacitated => {
            if current_injury == InjuryState::Incapacitated && raw_remaining <= 0.0 {
                injury = InjuryState::Killed;
                0.0
            } else {
                raw_remaining.max(MIN_INCAPACITATED_CONDITION.min(current_condition))
            }
        }
        InjuryState::LightlyWounded => {
            if raw_remaining <= -25.0 {
                injury = InjuryState::Killed;
                0.0
            } else if raw_remaining <= spec.collapse_condition {
                injury = InjuryState::Incapacitated;
                raw_remaining.max(8.0_f64.min(current_condition))
            } else {
                raw_remaining
            }
        }
        InjuryState::Healthy => raw_remaining.max(0.0),
    };

    let bleeding_rate = match injury {
        InjuryState::Killed | InjuryState::Healthy => 0.0,
        InjuryState::Incapacitated => bleed_wia,
        InjuryState::LightlyWounded => bleed_light,
    };

    TraumaOutcome {
        zone,
        new_condition,
        condition_loss: (current_condition - new_condition).max(0.0),
        injury,
        bleeding_rate,
    }
}
