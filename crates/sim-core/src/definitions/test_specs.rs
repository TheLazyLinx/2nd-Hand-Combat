//! Test-only catalog fixtures: compressed-scale weapons, bayonet, morale, and unit specs for
//! small-arena unit tests, appended as the last part of each catalog table so production entries
//! keep the same positions in every build.

use super::melee::STANDARD_BUTT_STROKE;
use super::*;
use crate::inventory::{
    ITEM_FRAG_GRENADE, ITEM_TEST_BAYONET, ITEM_TEST_BAYONET_RIFLE, ITEM_TEST_CARBINE,
    ITEM_TEST_RIFLE,
};

// Explicit indices after the eight production weapons; checked against their specs below.
pub(crate) const WEAPON_TEST_CARBINE: WeaponId = WeaponId(8);
pub(crate) const WEAPON_TEST_BAYONET_RIFLE: WeaponId = WeaponId(9);
pub(crate) const WEAPON_TEST_RIFLE: WeaponId = WeaponId(10);

pub(super) const TEST_WEAPONS: [&WeaponSpec; 3] = [
    &TEST_CARBINE_SPEC,
    &TEST_BAYONET_RIFLE_SPEC,
    &TEST_RIFLE_SPEC,
];
pub(super) const TEST_BAYONETS: [&BayonetSpec; 1] = [&TEST_BAYONET_SPEC];
pub(super) const TEST_UNITS: [&UnitSpec; 4] = [
    &TEST_SCOUT_SPEC,
    &TEST_RIFLEMAN_SPEC,
    &TEST_LEGACY_INFANTRY_SPEC,
    &TEST_INSTANT_INFANTRY_SPEC,
];

const _: () = {
    assert!(names(WEAPON_TEST_CARBINE, "test-carbine"));
    assert!(names(WEAPON_TEST_BAYONET_RIFLE, "test-bayonet-rifle"));
    assert!(names(WEAPON_TEST_RIFLE, "test-rifle"));
};

// ------------------------------------------------------------------ weapons

/// Test-only compressed-scale rifle for small-arena morale/melee unit tests (no magazine, no melee).
pub(crate) const TEST_RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-rifle",
    range: 12.0,
    max_range: 40.0,
    damage: 20.0,
    dispersion_moa: 60.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 1.0,
    moving_fire_multiplier: 1.0,
    melee: None,
    compatible_bayonets: &[],
    magazine: None,
    line_up_factor: 1.0,
    sight_floor_moa: 0.0,
    ballistics: None,
};

pub(crate) const TEST_CARBINE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-carbine",
    range: 5.0,
    max_range: 25.0,
    damage: 20.0,
    dispersion_moa: 80.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 1.0,
    moving_fire_multiplier: 1.0,
    melee: None,
    compatible_bayonets: &[],
    magazine: None,
    line_up_factor: 1.0,
    sight_floor_moa: 0.0,
    ballistics: None,
};

/// Test rifle: compressed-scale rifle ballistics plus a butt stroke and a compatible test bayonet.
pub(crate) const TEST_BAYONET_RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-bayonet-rifle",
    melee: Some(TEST_BUTT_STROKE),
    compatible_bayonets: &[ITEM_TEST_BAYONET],
    ..TEST_RIFLE_SPEC
};

// ------------------------------------------------------------------ melee

/// Provisional test rifle butt stroke (test-map scale).
pub(crate) const TEST_BUTT_STROKE: MeleeSpec = STANDARD_BUTT_STROKE;

pub(crate) const TEST_BAYONET_SPEC: BayonetSpec = BayonetSpec {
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

// ------------------------------------------------------------------ units

/// The generic infantry without an aiming skill: he fires on his weapon cycle at the fixed
/// `marksmanship_moa`, as production `infantry` did before it gained the ADR 0026 aiming skill. Mechanical unit
/// tests (wall obstruction, friendly-fire restraint, simultaneous resolution) use him so a shot
/// resolves on the first combat step; the aiming pipeline is covered by the 1914 and
/// production-infantry tests.
const TEST_INSTANT_INFANTRY_BASE: UnitSpec = UnitSpec {
    id: "test-instant-infantry",
    name: "Test Instant Infantry",
    aim: None,
    ..INFANTRY_BASE
};
const TEST_INSTANT_INFANTRY_PRONE_POSTURE: UnitSpec =
    morale::prone_posture(TEST_INSTANT_INFANTRY_BASE);
const TEST_INSTANT_INFANTRY_KNEELING_POSTURE: UnitSpec =
    morale::kneeling_posture(TEST_INSTANT_INFANTRY_BASE);
const TEST_INSTANT_INFANTRY_PRONE: ProneSpec = morale::prone_spec(
    &TEST_INSTANT_INFANTRY_PRONE_POSTURE,
    &TEST_INSTANT_INFANTRY_KNEELING_POSTURE,
);
pub(crate) const TEST_INSTANT_INFANTRY_SPEC: UnitSpec = UnitSpec {
    prone: Some(&TEST_INSTANT_INFANTRY_PRONE),
    ..TEST_INSTANT_INFANTRY_BASE
};

/// Pre-Sprint-D compressed-scale tactical radii (used by test-only small-arena specs).
pub(crate) const LEGACY_TACTICS: TacticsSpec = TacticsSpec {
    reposition_radius: 3.0,
    fallback_radius: 5.0,
    investigate_max_radius: 24.0,
    investigate_max_cost: 40.0,
    threat_moved_distance: 2.0,
    quiet_decision_interval_ticks: 10,
    contact_radius: 0.0,
    stagger_first_decision: false,
    fastest_route_ignores_threats: false,
    reposition_threat_limit: 0,
    reposition_sample_spacing: 0.0,
    decide_on_retarget: true,
    investigate_within_hold_radius: false,
};

/// Test-only morale-free, compressed-scale infantry spec for small-arena morale/melee unit tests.
const TEST_LEGACY_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_TEST_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_FRAG_GRENADE, 2),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

pub(crate) const TEST_LEGACY_INFANTRY_SPEC: UnitSpec = UnitSpec {
    id: "test-dummy",
    name: "Test Dummy",
    max_hp: 100.0,
    speed: 2.0,
    eye_height: 1.6,
    muzzle_height: 1.4,
    body_radius: 0.25,
    body_height: 1.75,
    target_heights: [0.4, 0.9, 1.4],
    spotting_range: 14.0,
    voice_range: 25.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 360.0,
    aim: None,
    drill: 1.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: TEST_LEGACY_LOADOUT,
    morale: None,
    prone: None,
    charge_speed_multiplier: 1.0,
    melee_skill: 1.0,
    tactics: &LEGACY_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    conspicuity: 1.0,
    wounds: None,
    default_proficiencies: &[],
};

const TEST_SCOUT_DEFAULT_LOADOUT: &[(ItemId, u32)] =
    &[(ITEM_TEST_CARBINE, 1), (ITEM_RIFLE_AMMO, 60)];

pub(crate) const TEST_SCOUT_SPEC: UnitSpec = UnitSpec {
    id: "test-scout",
    name: "Test Scout",
    max_hp: 100.0,
    speed: 4.0,
    eye_height: 2.2,
    muzzle_height: 2.0,
    body_radius: 0.25,
    body_height: 2.3,
    target_heights: [0.6, 1.2, 1.9],
    spotting_range: 18.0,
    voice_range: 25.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 360.0,
    aim: None,
    drill: 1.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: TEST_SCOUT_DEFAULT_LOADOUT,
    morale: None,
    prone: None,
    charge_speed_multiplier: 1.0,
    melee_skill: 1.0,
    tactics: &LEGACY_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    conspicuity: 1.0,
    wounds: None,
    default_proficiencies: &[],
};

/// Test rifleman loadout: the legacy infantry loadout with the test bayonet rifle and a bayonet.
pub(crate) const TEST_RIFLEMAN_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_TEST_BAYONET_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_TEST_BAYONET, 1),
    (ITEM_FRAG_GRENADE, 2),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

/// Baseline infantry speed for tests and oracles.
pub(crate) const SPEED: f64 = INFANTRY_SPEC.speed;

// ------------------------------------------------------------------ morale

/// Provisional test-scale morale spec (radii scaled to <= 32 m test maps; ADR 0014 §12).
pub(crate) const TEST_MORALE_SPEC: MoraleSpec = MoraleSpec {
    base_morale: 80.0,
    discipline: 1.0,
    suppression_radius: 1.5,
    near_miss_suppression: 25.0,
    impact_suppression: 15.0,
    blast_suppression: 40.0,
    blast_suppression_radius_factor: 3.0,
    suppression_decay_per_second: 8.0,
    suppression_decay_cover_multiplier: 1.5,
    suppression_loss_per_second: 3.0,
    wound_morale_per_hp: 0.5,
    casualty_shock: 12.0,
    // Equal to `casualty_shock`: the test spec keeps the original per-casualty rule.
    casualty_surge_shock: 12.0,
    casualty_threshold: 0.10,
    casualty_half_life_seconds: 5.0,
    casualty_notice_radius: f64::INFINITY,
    casualty_notice_group_only: false,
    // Losses do not wear a section down: the test spec keeps its original casualty rule.
    attrition_break_share: 0.0,
    attrition_break_spread: 0.0,
    attrition_leader_share: 0.0,
    break_shock: 6.0,
    leader_loss_shock: 15.0,
    flank_radius: 15.0,
    flank_arc_degrees: 90.0,
    flanked_loss_per_second: 1.5,
    flanked_building_multiplier: 0.5,
    outnumbered_loss_per_second: 0.5,
    leader_loss_multiplier: 0.6,
    cohesion_radius: 4.0,
    cohesion_per_ally: 0.05,
    cohesion_cap: 0.30,
    cover_protection_threshold: 0.5,
    cover_loss_multiplier: 0.75,
    rested_cover_aim_multiplier: 1.0,
    morale_recovery_per_second: 1.0,
    recovery_suppression_max: 20.0,
    recovery_quiet_seconds: 5.0,
    shaken_below: 60.0,
    shaken_recover: 70.0,
    pinned_above: 60.0,
    pinned_release: 30.0,
    broken_below: 20.0,
    // Immediate: the morale tests keep their timing.
    break_delay_seconds: 0.0,
    rally_morale: 40.0,
    rally_suppression_max: 20.0,
    surrender_range: 3.0,
    pinned_surrender_range: 0.0,
    surrender_escape_arc_degrees: 60.0,
    surrender_friends: 3,
    surrender_friend_radius: 2.0,
    rescue_seconds: 1.0,
    flee_edge_distance: 1.0,
    rout_speed_multiplier: 1.4,
    shaken_advance_multiplier: 0.8,
    pinned_cooldown_multiplier: 2.0,
    pinned_move_radius: 2.0,
    suppression_aim_factor: 1.0,
    exertion_aim_factor: 0.6,
    shaken_aim_multiplier: 1.25,
    pinned_aim_multiplier: 1.5,
    exertion_walk_per_second: 0.4,
    exertion_walk_ceiling: 30.0,
    exertion_recovery_per_second: 2.0,
    exertion_move_penalty: 0.3,
    shock_range: 6.0,
    charge_steadiness: 0.0,
};

/// Test rifleman: small-arena test geometry, weapon, and loadout plus morale and prone posture.
const TEST_RIFLEMAN_BASE: UnitSpec = UnitSpec {
    id: "test-rifleman",
    name: "Test Rifleman",
    morale: Some(&TEST_MORALE_SPEC),
    prone: None,
    default_loadout: TEST_RIFLEMAN_LOADOUT,
    charge_speed_multiplier: 2.0,
    ..TEST_LEGACY_INFANTRY_SPEC
};

const TEST_RIFLEMAN_PRONE_POSTURE: UnitSpec = UnitSpec {
    eye_height: 0.35,
    muzzle_height: 0.30,
    body_height: 0.45,
    target_heights: [0.10, 0.22, 0.35],
    speed: TEST_RIFLEMAN_BASE.speed * 0.25,
    ..TEST_RIFLEMAN_BASE
};

const TEST_RIFLEMAN_PRONE: ProneSpec = ProneSpec {
    posture: &TEST_RIFLEMAN_PRONE_POSTURE,
    shooter_multiplier: 0.7,
    down_seconds: 1.0,
    up_seconds: 1.5,
    kneeling: None,
    kneel_shooter_multiplier: 1.0,
    kneel_seconds: 0.7,
};

pub(crate) const TEST_RIFLEMAN_SPEC: UnitSpec = UnitSpec {
    prone: Some(&TEST_RIFLEMAN_PRONE),
    ..TEST_RIFLEMAN_BASE
};
