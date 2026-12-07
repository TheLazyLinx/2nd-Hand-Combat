//! Officer experience command capacities, soft span-of-command overload, and 2IC handover
//! experience inheritance (ADR 0024 §1).
//!
//! Invariant: pure functions of `OfficerExperience`, active group count, and commander placement;
//! zero RNG and zero unseen-enemy state.

use crate::{definitions::STEP, types::*, unit::Unit};

/// Extra dispatch delay (seconds) per active subordinate group beyond `direct_span`.
pub(crate) const SPAN_OVERLOAD_SECONDS_PER_GROUP: f64 = 1.0;

/// Maximum step count supported by the engine for any `OrderPlan` (Master tier cap).
pub(crate) const ENGINE_MAX_PLAN_STEPS: usize = 4;
/// Maximum contingency branches supported by the engine (Veteran/Master tier cap).
pub(crate) const ENGINE_MAX_CONTINGENCIES: usize = 2;
/// Maximum steps allowed inside a single `ContingencyBranch` (ADR 0024 §3).
pub(crate) const ENGINE_MAX_CONTINGENCY_STEPS: usize = 2;
/// Maximum length of a contingency branch label (`str::len`, so bytes of UTF-8).
pub(crate) const CONTINGENCY_LABEL_MAX: usize = 48;

/// Command capacity metrics for an `OfficerExperience` tier (ADR 0024 §1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExperienceProfile {
    pub direct_span: u32,
    pub max_queue_steps: u32,
    pub max_contingencies: u32,
    pub friction_multiplier: f64,
}

/// Returns the ADR 0024 §1 capacity & friction profile for `exp`.
#[inline]
pub(crate) const fn profile(exp: OfficerExperience) -> ExperienceProfile {
    match exp {
        OfficerExperience::Green => ExperienceProfile {
            direct_span: 2,
            max_queue_steps: 1,
            max_contingencies: 0,
            friction_multiplier: 1.20,
        },
        OfficerExperience::Regular => ExperienceProfile {
            direct_span: 4,
            max_queue_steps: 2,
            max_contingencies: 1,
            friction_multiplier: 1.00,
        },
        OfficerExperience::Veteran => ExperienceProfile {
            direct_span: 6,
            max_queue_steps: 3,
            max_contingencies: 2,
            friction_multiplier: 0.90,
        },
        OfficerExperience::Master => ExperienceProfile {
            direct_span: 8,
            max_queue_steps: 4,
            max_contingencies: 2,
            friction_multiplier: 0.85,
        },
    }
}

/// Demotes an officer experience tier by one step (minimum `Green`) when a 2IC without an
/// explicit `officer_experience` override assumes command (ADR 0024 §1).
#[inline]
pub(crate) const fn demote(exp: OfficerExperience) -> OfficerExperience {
    match exp {
        OfficerExperience::Master => OfficerExperience::Veteran,
        OfficerExperience::Veteran => OfficerExperience::Regular,
        OfficerExperience::Regular | OfficerExperience::Green => OfficerExperience::Green,
    }
}

/// Resolves the starting commander's experience tier from its `UnitPlacement` (default `Regular`).
#[inline]
pub(crate) fn initial_experience(units: &[Unit], commander_id: Option<u32>) -> OfficerExperience {
    commander_id
        .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
        .and_then(|idx| units[idx].placement.officer_experience)
        .unwrap_or_default()
}

/// Resolves the 2IC successor's experience tier on handover: uses the successor's explicit
/// `officer_experience` if authored, otherwise one tier below the fallen commander (min `Green`).
#[inline]
pub(crate) fn handover_experience(
    units: &[Unit],
    successor_id: u32,
    previous: OfficerExperience,
) -> OfficerExperience {
    units
        .binary_search_by_key(&successor_id, |u| u.placement.id)
        .ok()
        .and_then(|idx| units[idx].placement.officer_experience)
        .unwrap_or_else(|| demote(previous))
}

/// Soft span-of-command overload penalty (in 20 Hz ticks) when commanding more active direct
/// subordinate groups than `profile(exp).direct_span`.
#[inline]
pub(crate) fn overload_delay_ticks(exp: OfficerExperience, active_direct_groups: u32) -> u32 {
    let span = profile(exp).direct_span;
    let excess = active_direct_groups.saturating_sub(span);
    if excess == 0 {
        return 0;
    }
    ((excess as f64 * SPAN_OVERLOAD_SECONDS_PER_GROUP) / STEP).round() as u32
}
