//! Melee, bayonet, and charge specifications (ADR 0015).
//!
//! Invariant: every value is provisional tuning data. Weapons without a `MeleeSpec` (including
//! the legacy `rifle`) can never strike, fix a bayonet, or charge, so legacy battles never create
//! a melee pairing and their outcomes stay bit-identical.

#[cfg(test)]
use crate::inventory::ITEM_TEST_BAYONET;
use crate::inventory::{ItemId, ITEM_BAYONET};

/// How a melee weapon is wielded; reach is derived from it and real lengths (ADR 0017 §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grip {
    /// Rifle with a fixed bayonet, thrust with both hands.
    TwoHandThrust,
    /// Rifle swung butt-first, no bayonet.
    ButtStroke,
    /// One-handed sabre or sword.
    OneHandCut,
}

/// One close-combat weapon mode: butt stroke, fixed bayonet, or blade (ADR 0015 §1, ADR 0017 §8).
#[derive(Debug, Clone, Copy)]
pub(crate) struct MeleeSpec {
    pub grip: Grip,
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
    // Recorded physical dimensions, reserved for future terrain collision (ADR 0017 §8).
    #[allow(dead_code)]
    pub blade_length_mm: u32,
    #[allow(dead_code)]
    pub overall_length_mm: u32,
    /// How far the tip extends past the muzzle when fixed (ADR 0017 §8).
    pub projection_mm: u32,
    pub fix_seconds: f64,
    /// Shooter-term multiplier with the bayonet fixed (`> 1.0` is a small penalty).
    pub shooter_multiplier: f64,
}

/// An officer's sabre or sword worn on the belt (ADR 0017 §1).
#[derive(Debug)]
pub(crate) struct BladeSpec {
    pub item: ItemId,
    pub melee: MeleeSpec,
    pub blade_length_mm: u32,
    // Reserved for future terrain collision (ADR 0017 §8).
    #[allow(dead_code)]
    pub overall_length_mm: u32,
    pub draw_seconds: f64,
    pub sheathe_seconds: f64,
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
    /// Reach kinematics (ADR 0017 §8).
    pub rear_grip_from_butt_m: f64,
    pub two_hand_extension_m: f64,
    pub lunge_m: f64,
    pub butt_stroke_fraction: f64,
    pub guard_to_hand_m: f64,
    /// Quiet spell before an `onCharge` soldier sheathes its blade (ADR 0017 §3).
    pub sheathe_after_seconds: f64,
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
    // Provisional reach kinematics (ADR 0017 §8).
    rear_grip_from_butt_m: 0.25,
    two_hand_extension_m: 0.35,
    lunge_m: 0.30,
    butt_stroke_fraction: 0.25,
    guard_to_hand_m: 0.05,
    sheathe_after_seconds: 5.0,
};

/// Provisional standard rifle butt stroke (shared by base rifle and 1914 rifles; ADR 0017 §8).
pub(crate) const STANDARD_BUTT_STROKE: MeleeSpec = MeleeSpec {
    grip: Grip::ButtStroke,
    strike_seconds: 1.0,
    damage: 30.0,
    attack: 0.8,
    defence: 0.9,
};

/// Standard bayonet compatible with the base service rifle (`ITEM_BAYONET`).
const STANDARD_BAYONET_SPEC: BayonetSpec = BayonetSpec {
    item: ITEM_BAYONET,
    melee: MeleeSpec {
        grip: Grip::TwoHandThrust,
        strike_seconds: 1.3,
        damage: 60.0,
        attack: 1.0,
        defence: 1.0,
    },
    blade_length_mm: 520,
    overall_length_mm: 640,
    projection_mm: 520,
    fix_seconds: 4.0,
    shooter_multiplier: 1.05,
};

/// Provisional test rifle butt stroke (test-map scale).
#[cfg(test)]
pub(crate) const TEST_BUTT_STROKE: MeleeSpec = STANDARD_BUTT_STROKE;

#[cfg(test)]
const TEST_BAYONET_SPEC: BayonetSpec = BayonetSpec {
    item: ITEM_TEST_BAYONET,
    melee: MeleeSpec {
        grip: Grip::TwoHandThrust,
        strike_seconds: 1.2,
        damage: 50.0,
        attack: 1.0,
        defence: 1.0,
    },
    blade_length_mm: 370,
    overall_length_mm: 500,
    projection_mm: 370,
    fix_seconds: 4.0,
    shooter_multiplier: 1.05,
};

#[cfg(not(test))]
const BAYONETS: [&BayonetSpec; 1] = [&STANDARD_BAYONET_SPEC];
#[cfg(test)]
const BAYONETS: [&BayonetSpec; 2] = [&STANDARD_BAYONET_SPEC, &TEST_BAYONET_SPEC];

/// Bayonet specification for an inventory item, if it is a bayonet.
pub(crate) fn bayonet_spec(item: ItemId) -> Option<&'static BayonetSpec> {
    BAYONETS
        .iter()
        .copied()
        .chain(super::ww1::BAYONETS.iter().copied())
        .find(|b| b.item == item)
}

/// Blade specification for an inventory item, if it is a sabre or sword.
pub(crate) fn blade_spec(item: ItemId) -> Option<&'static BladeSpec> {
    super::ww1::BLADES.iter().copied().find(|b| b.item == item)
}
