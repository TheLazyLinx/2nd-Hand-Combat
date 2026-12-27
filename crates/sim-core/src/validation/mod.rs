//! Scenario structural safety gate, gameplay validation, and editor terrain analysis.
//! `mod.rs` holds the engine limits, `ModeRules`, and shared doctrine and loadout checks;
//! `structural.rs` the safety gate run before any terrain work; `scenario.rs` draft and start
//! validation; `analysis.rs` the editor's terrain and doctrine analysis.
//!
//! Invariant: engine structural limits (`ENGINE_MAX_*`) are separated from mode rules (`ModeRules`,
//! e.g., Skirmish's per-faction cap) so larger modes and benchmarks can exceed Skirmish limits.

use crate::{
    definitions::unit_spec,
    inventory::{item_id_by_str, Inventory, InventoryError},
    map,
    types::*,
};
use std::collections::HashSet;

mod analysis;
mod scenario;
mod structural;
pub use analysis::*;
pub use scenario::*;
pub(crate) use structural::first_blocked;
use structural::*;

pub const ENGINE_MAX_UNITS: usize = 10_000;
pub const ENGINE_MAX_FACTIONS: usize = 256;
pub const ENGINE_MAX_LOADOUTS: usize = 256;
pub const ENGINE_MAX_LOADOUT_ENTRIES: usize = 64;
// Raised from 8 to 100 by the project owner on 29 November 2026 so built-in scenarios such as
// Bois-le-Comte (49 vs 33) can start in the browser.
pub const SKIRMISH_MAX_PER_FACTION: u32 = 100;
/// Two soldiers placed nearer to each other than this overlap, metres.
pub(crate) const MIN_PLACEMENT_GAP_M: f64 = 0.5;
/// Longest group, faction, loadout or objective name, counted by `name_valid`.
pub(crate) const NAME_MAX: usize = 64;

/// True when `name` is not blank and at most `max` characters long. Characters are UTF-16 units,
/// as the browser counts them (`String.length`, an input's `maxlength`), so a name the client
/// accepts is never refused here.
pub(crate) fn name_valid(name: &str, max: usize) -> bool {
    !name.trim().is_empty() && name.encode_utf16().count() <= max
}

/// Mode-level validation limits decoupled from core engine structural safety bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeRules {
    pub max_per_faction: Option<u32>,
}

impl ModeRules {
    pub const fn engine() -> Self {
        Self {
            max_per_faction: None,
        }
    }

    pub const fn skirmish() -> Self {
        Self {
            max_per_faction: Some(SKIRMISH_MAX_PER_FACTION),
        }
    }
}

fn rule_valid(v: f64, r: &Rule) -> bool {
    v.is_finite()
        && (r.min..=r.max).contains(&v)
        && (((v - r.min) / r.step).round() - (v - r.min) / r.step).abs() < 1e-8
}

fn grenade_doctrine_valid(g: &GrenadeDoctrine) -> bool {
    let r = crate::definitions::doctrine_rules();
    rule_valid(g.max_distance, &r.grenade_max_distance)
        && rule_valid(g.min_enemies as f64, &r.grenade_min_enemies)
        && rule_valid(g.safety_margin, &r.grenade_safety_margin)
        && g.max_distance > crate::consumables::BLAST_RADIUS + g.safety_margin
}

fn medical_doctrine_valid(m: &MedicalDoctrine) -> bool {
    let r = crate::definitions::doctrine_rules();
    rule_valid(m.safe_seconds, &r.medical_safe_seconds)
        && rule_valid(m.cooldown_seconds, &r.medical_cooldown_seconds)
}

fn validate_doctrine_overrides(
    overrides: &DoctrineOverrides,
    unit_id: Option<u32>,
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    let rules = crate::definitions::doctrine_rules();
    let bad_basic = overrides
        .engagement_distance
        // Range only: fractional distances were always accepted, so no step check.
        .is_some_and(|v| {
            !v.is_finite()
                || !(rules.engagement_distance.min..=rules.engagement_distance.max).contains(&v)
        })
        || overrides
            .fallback_hp
            .is_some_and(|v| !v.is_finite() || !(0.0..=100.0).contains(&v))
        || overrides
            .charge_distance
            .is_some_and(|v| !rule_valid(v, &rules.charge_distance))
        || overrides
            .max_shooters_per_target
            .is_some_and(|v| !rule_valid(v as f64, &rules.max_shooters_per_target))
        || overrides
            .formation_spacing
            .is_some_and(|v| !rule_valid(v, &rules.formation_spacing))
        || overrides
            .deployment_inertia
            .is_some_and(|v| !rule_valid(v, &rules.deployment_inertia));
    if bad_basic {
        add(
            IssueCode::InvalidDoctrine,
            "Doctrine values are outside the supported range.".into(),
            unit_id,
        );
    }
    let bad_inventory = overrides
        .grenades
        .as_ref()
        .is_some_and(|g| !grenade_doctrine_valid(g))
        || overrides
            .medical
            .as_ref()
            .is_some_and(|m| !medical_doctrine_valid(m));
    if bad_inventory {
        add(
            IssueCode::InvalidInventoryDoctrine,
            "Inventory doctrine values are outside supported ranges or inconsistent.".into(),
            unit_id,
        );
    }
}

fn loadout_error_message(error: InventoryError) -> &'static str {
    match error {
        InventoryError::UnknownItem => "Loadout references an unknown catalog item.",
        InventoryError::InvalidQuantity => "Loadout item quantities must be positive.",
        InventoryError::DuplicateItem => "Loadout contains duplicate item entries.",
        InventoryError::Capacity => "Loadout exceeds unit weight or stowed volume capacity.",
        InventoryError::InvalidHands => "Loadout violates equipment hand-slot rules.",
        InventoryError::Overflow => "Loadout quantities overflow capacity calculations.",
        InventoryError::InvalidEntry
        | InventoryError::NotConsumable
        | InventoryError::Unavailable => "Loadout contains an invalid equipment entry.",
    }
}

#[cfg(test)]
mod analysis_tests;
#[cfg(test)]
mod name_tests;
#[cfg(test)]
mod tests;
