//! Melee, bayonet, and charge specifications (ADR 0015).
//!
//! Invariant: every value is provisional tuning data. Weapons without a `MeleeSpec` (including
//! the legacy `rifle`) can never strike, fix a bayonet, or charge, so legacy battles never create
//! a melee pairing and their outcomes stay bit-identical.

use crate::inventory::ItemId;
#[cfg(test)]
use crate::inventory::ITEM_TEST_BAYONET;

/// One close-combat weapon mode: rifle butt stroke or a fixed bayonet (ADR 0015 §1).
#[derive(Debug, Clone, Copy)]
pub(crate) struct MeleeSpec {
    /// Edge-to-edge striking distance: centre distance minus both body radii (metres).
    pub reach_m: f64,
    pub strike_seconds: f64,
    pub damage: f64,
    pub attack: f64,
    pub defence: f64,
}

/// A bayonet that fixes onto compatible rifles (ADR 0015 §1–§2).
#[derive(Debug)]
pub(crate) struct BayonetSpec {
    pub item: ItemId,
    pub melee: MeleeSpec,
    pub fix_seconds: f64,
    /// Shooter-term multiplier with the bayonet fixed (`> 1.0` is a small penalty).
    pub shooter_multiplier: f64,
}

/// Scale-independent melee, charge, and shock constants (ADR 0015 §11). Scale-dependent values
/// (`shock_range`) live in `MoraleSpec`.
pub(crate) struct MeleeTuning {
    pub initiative_delay_seconds: f64,
    pub charge_impact_bonus: f64,
    pub unarmed_defence: f64,
    pub prone_melee_defence: f64,
    pub melee_exertion_penalty: f64,
    pub exertion_melee_per_second: f64,
    pub exertion_charge_per_second: f64,
    pub charge_max_start_exertion: f64,
    pub charge_winded_exertion: f64,
    pub charge_lose_target_factor: f64,
    pub shock_check_interval_seconds: f64,
    pub shock_leader_bonus: f64,
    pub shock_cover_bonus: f64,
    pub shock_numbers_per_unit: f64,
    pub shock_numbers_cap: f64,
    pub shock_discipline_weight: f64,
    pub shock_min_probability: f64,
    pub shock_max_probability: f64,
}

// Provisional (ADR 0015 §11).
pub(crate) const MELEE: MeleeTuning = MeleeTuning {
    initiative_delay_seconds: 0.6,
    charge_impact_bonus: 1.3,
    unarmed_defence: 0.3,
    prone_melee_defence: 0.6,
    melee_exertion_penalty: 0.5,
    exertion_melee_per_second: 4.0,
    exertion_charge_per_second: 2.5,
    charge_max_start_exertion: 60.0,
    charge_winded_exertion: 95.0,
    charge_lose_target_factor: 1.5,
    shock_check_interval_seconds: 5.0,
    shock_leader_bonus: 0.15,
    shock_cover_bonus: 0.10,
    shock_numbers_per_unit: 0.05,
    shock_numbers_cap: 4.0,
    shock_discipline_weight: 0.2,
    shock_min_probability: 0.05,
    shock_max_probability: 0.95,
};

/// Provisional test rifle butt stroke (test-map scale).
#[cfg(test)]
pub(crate) const TEST_BUTT_STROKE: MeleeSpec = MeleeSpec {
    reach_m: 0.9,
    strike_seconds: 1.0,
    damage: 30.0,
    attack: 0.8,
    defence: 0.9,
};

#[cfg(test)]
const TEST_BAYONET_SPEC: BayonetSpec = BayonetSpec {
    item: ITEM_TEST_BAYONET,
    melee: MeleeSpec {
        reach_m: 1.6,
        strike_seconds: 1.2,
        damage: 50.0,
        attack: 1.0,
        defence: 1.0,
    },
    fix_seconds: 4.0,
    shooter_multiplier: 1.05,
};

#[cfg(not(test))]
const BAYONETS: [&BayonetSpec; 0] = [];
#[cfg(test)]
const BAYONETS: [&BayonetSpec; 1] = [&TEST_BAYONET_SPEC];

/// Bayonet specification for an inventory item, if it is a bayonet.
pub(crate) fn bayonet_spec(item: ItemId) -> Option<&'static BayonetSpec> {
    BAYONETS.iter().copied().find(|b| b.item == item)
}
