//! August 1914 catalog (ADR 0016 §5, ADR 0017 §5 and §8): French and German infantry and officers,
//! rifles, pistols, ammunition, bayonets, blades, and the field dressing.
//!
//! Invariants:
//! - Physical dimensions and masses follow the sourced table in ADR 0017 §8; ballistic, timing,
//!   morale, and contest values are provisional gameplay calibration (`// Provisional`).
//! - New entries only: legacy `infantry` / `rifle` keep their compressed values (decision D2).

use super::{
    BayonetSpec, BladeSpec, Grip, MagazineSpec, MeleeSpec, MoraleSpec, ProneSpec, Reload,
    TacticsSpec, UnitSpec, WeaponId, WeaponSpec,
};
use crate::{
    inventory::{ItemId, ItemSpec, ITEM_ENTRENCHING_TOOL, ITEM_RATION, ITEM_WATER},
    types::ItemCategory,
};

// ------------------------------------------------------------------ IDs
pub(crate) const ITEM_LEBEL: ItemId = ItemId(7);
pub(crate) const ITEM_8MM_LEBEL: ItemId = ItemId(8);
pub(crate) const ITEM_LEBEL_BAYONET: ItemId = ItemId(9);
pub(crate) const ITEM_GEWEHR_98: ItemId = ItemId(10);
pub(crate) const ITEM_792_MAUSER: ItemId = ItemId(11);
pub(crate) const ITEM_SG_98_BAYONET: ItemId = ItemId(12);
pub(crate) const ITEM_M1892: ItemId = ItemId(13);
pub(crate) const ITEM_8MM_92: ItemId = ItemId(14);
pub(crate) const ITEM_C96: ItemId = ItemId(15);
pub(crate) const ITEM_763_MAUSER: ItemId = ItemId(16);
// Referenced by the Bois-le-Comte scenario preset (Sprint D Phase 17).
#[allow(dead_code)]
pub(crate) const ITEM_C96_RED9: ItemId = ItemId(17);
pub(crate) const ITEM_9MM_PARABELLUM: ItemId = ItemId(18);
pub(crate) const ITEM_SABRE_1882: ItemId = ItemId(19);
pub(crate) const ITEM_DEGEN_1889: ItemId = ItemId(20);
pub(crate) const ITEM_FIELD_DRESSING: ItemId = ItemId(21);
/// Number of 1914 items (indices 7..=21).
pub(crate) const ITEM_COUNT: usize = 15;

pub(crate) const WEAPON_LEBEL: WeaponId = WeaponId(1);
pub(crate) const WEAPON_GEWEHR_98: WeaponId = WeaponId(2);
pub(crate) const WEAPON_M1892: WeaponId = WeaponId(3);
pub(crate) const WEAPON_C96: WeaponId = WeaponId(4);
pub(crate) const WEAPON_C96_RED9: WeaponId = WeaponId(5);

// ------------------------------------------------------------------ items
#[allow(clippy::too_many_arguments)] // one positional row per catalog item keeps the table readable
const fn item(
    id: &'static str,
    name: &'static str,
    category: ItemCategory,
    mass: u32,
    volume: u32,
    hands: u32,
    weapon: Option<WeaponId>,
    length_mm: u32,
    width_mm: u32,
) -> ItemSpec {
    ItemSpec {
        id,
        name,
        category,
        mass,
        volume,
        hands,
        weapon,
        length_mm,
        width_mm,
    }
}

use ItemCategory::{Ammo, Bayonet, Blade, Medical, Weapon};
// Masses as carried (ADR 0017 §8); widths are estimates reserved for future collision.
pub(crate) const ITEMS: [ItemSpec; ITEM_COUNT] = [
    item(
        "lebel-1886",
        "Lebel Mle 1886/93",
        Weapon,
        4240,
        6000,
        2,
        Some(WEAPON_LEBEL),
        1303,
        130,
    ),
    item(
        "8mm-lebel",
        "8 mm Lebel round",
        Ammo,
        29,
        12,
        0,
        None,
        75,
        13,
    ),
    item(
        "lebel-bayonet",
        "Épée bayonet Mle 1886",
        Bayonet,
        620,
        500,
        0,
        None,
        640,
        25,
    ),
    item(
        "gewehr-98",
        "Gewehr 98",
        Weapon,
        4090,
        6000,
        2,
        Some(WEAPON_GEWEHR_98),
        1250,
        130,
    ),
    item(
        "792-mauser",
        "7.92 mm Mauser round",
        Ammo,
        26,
        11,
        0,
        None,
        82,
        12,
    ),
    item(
        "sg-98-bayonet",
        "Seitengewehr 98",
        Bayonet,
        750,
        500,
        0,
        None,
        650,
        30,
    ),
    item(
        "m1892-revolver",
        "Modèle 1892 revolver",
        Weapon,
        840,
        1000,
        1,
        Some(WEAPON_M1892),
        240,
        140,
    ),
    item(
        "8mm-92",
        "8 mm French Ordnance round",
        Ammo,
        12,
        4,
        0,
        None,
        37,
        10,
    ),
    item(
        "c96",
        "Mauser C96",
        Weapon,
        1130,
        1500,
        1,
        Some(WEAPON_C96),
        312,
        150,
    ),
    item(
        "763-mauser",
        "7.63 mm Mauser round",
        Ammo,
        11,
        4,
        0,
        None,
        35,
        10,
    ),
    item(
        "c96-red9",
        "Mauser C96 \"Red 9\"",
        Weapon,
        1130,
        1500,
        1,
        Some(WEAPON_C96_RED9),
        312,
        150,
    ),
    item(
        "9mm-parabellum",
        "9 mm Parabellum round",
        Ammo,
        12,
        4,
        0,
        None,
        30,
        10,
    ),
    item(
        "sabre-1882",
        "Infantry officer's sabre M1882",
        Blade,
        1110,
        1000,
        0,
        None,
        1000,
        120,
    ),
    item(
        "degen-1889",
        "Infanterie-Offizier-Degen 1889",
        Blade,
        1100,
        1000,
        0,
        None,
        960,
        110,
    ),
    item(
        "field-dressing",
        "Field dressing",
        Medical,
        100,
        150,
        2,
        None,
        120,
        60,
    ),
];

// ------------------------------------------------------------------ weapons
// Provisional: rifle butt stroke (reach derived from rifle length, ADR 0017 §8).
const RIFLE_BUTT: MeleeSpec = MeleeSpec {
    grip: Grip::ButtStroke,
    strike_seconds: 1.0,
    damage: 30.0,
    attack: 0.8,
    defence: 0.9,
};

// Provisional ballistic and timing values (ADR 0016 §5, ADR 0017 §5).
pub(crate) const LEBEL: WeaponSpec = WeaponSpec {
    id: "lebel-1886",
    range: 400.0,
    max_range: 800.0,
    damage: 55.0,
    dispersion_moa: 4.0,
    ammo_item: ITEM_8MM_LEBEL,
    cooldown: 3.5,
    moving_fire_multiplier: 1.0,
    melee: Some(RIFLE_BUTT),
    compatible_bayonets: &[ITEM_LEBEL_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 8,
        reload: Reload::PerRound {
            seconds: 2.0,
            setup_seconds: 0.0,
        },
    }),
};
pub(crate) const GEWEHR_98: WeaponSpec = WeaponSpec {
    id: "gewehr-98",
    ammo_item: ITEM_792_MAUSER,
    cooldown: 3.0,
    compatible_bayonets: &[ITEM_SG_98_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 5,
        reload: Reload::Clip {
            rounds: 5,
            seconds: 4.5,
        },
    }),
    ..LEBEL
};
pub(crate) const M1892: WeaponSpec = WeaponSpec {
    id: "m1892-revolver",
    range: 25.0,
    max_range: 300.0,
    damage: 35.0,
    dispersion_moa: 12.0,
    ammo_item: ITEM_8MM_92,
    cooldown: 1.2,
    moving_fire_multiplier: 1.0,
    melee: None,
    compatible_bayonets: &[],
    magazine: Some(MagazineSpec {
        capacity: 6,
        reload: Reload::PerRound {
            seconds: 1.5,
            setup_seconds: 2.0,
        },
    }),
};
pub(crate) const C96: WeaponSpec = WeaponSpec {
    id: "c96",
    range: 50.0,
    max_range: 500.0,
    damage: 40.0,
    dispersion_moa: 10.0,
    ammo_item: ITEM_763_MAUSER,
    cooldown: 0.8,
    magazine: Some(MagazineSpec {
        capacity: 10,
        reload: Reload::Clip {
            rounds: 10,
            seconds: 6.0,
        },
    }),
    ..M1892
};
// Deliberate anachronism in 1914 (service from 1916), approved 29 November 2026 (ADR 0017).
pub(crate) const C96_RED9: WeaponSpec = WeaponSpec {
    id: "c96-red9",
    damage: 45.0,
    ammo_item: ITEM_9MM_PARABELLUM,
    ..C96
};

// ------------------------------------------------------------------ bayonets and blades
// Provisional contest values; lengths from ADR 0017 §8.
const LEBEL_BAYONET: BayonetSpec = BayonetSpec {
    item: ITEM_LEBEL_BAYONET,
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
const SG_98_BAYONET: BayonetSpec = BayonetSpec {
    item: ITEM_SG_98_BAYONET,
    overall_length_mm: 650,
    ..LEBEL_BAYONET
};
pub(crate) const BAYONETS: [&BayonetSpec; 2] = [&LEBEL_BAYONET, &SG_98_BAYONET];

const SABRE_1882: BladeSpec = BladeSpec {
    item: ITEM_SABRE_1882,
    melee: MeleeSpec {
        grip: Grip::OneHandCut,
        strike_seconds: 0.9,
        damage: 45.0,
        attack: 1.1,
        defence: 1.1,
    },
    blade_length_mm: 850,
    overall_length_mm: 1000,
    draw_seconds: 1.0,
    sheathe_seconds: 1.5,
};
const DEGEN_1889: BladeSpec = BladeSpec {
    item: ITEM_DEGEN_1889,
    melee: MeleeSpec {
        damage: 42.0,
        defence: 1.05,
        ..SABRE_1882.melee
    },
    blade_length_mm: 820,
    overall_length_mm: 960,
    ..SABRE_1882
};
pub(crate) const BLADES: [&BladeSpec; 2] = [&SABRE_1882, &DEGEN_1889];

// ------------------------------------------------------------------ morale, tactics, prone
// Provisional 1914-scale morale (ADR 0014 §12 values with 1914 radii).
const MORALE_1914: MoraleSpec = MoraleSpec {
    base_morale: 80.0,
    discipline: 1.0,
    suppression_radius: 3.0,
    near_miss_suppression: 25.0,
    impact_suppression: 15.0,
    blast_suppression: 40.0,
    blast_suppression_radius_factor: 3.0,
    suppression_decay_per_second: 8.0,
    suppression_decay_cover_multiplier: 1.5,
    suppression_loss_per_second: 3.0,
    wound_morale_per_hp: 0.5,
    // Provisional thresholded casualty shock (ADR 0014 §4 amendment): a few losses in a full
    // line cost little; past a tenth of local strength within seconds each loss surges.
    casualty_shock: 3.0,
    // M2 (29 November 2026): threshold 10% -> 15%, surge 50 -> 25.
    casualty_surge_shock: 25.0,
    casualty_threshold: 0.15,
    casualty_half_life_seconds: 5.0,
    casualty_notice_radius: 50.0,
    // M1: a soldier in a skirmish line watches his own section.
    casualty_notice_group_only: true,
    break_shock: 3.0,
    leader_loss_shock: 10.0,
    flank_radius: 150.0,
    flank_arc_degrees: 90.0,
    flanked_loss_per_second: 1.5,
    outnumbered_loss_per_second: 0.5,
    leader_loss_multiplier: 0.6,
    cohesion_radius: 10.0,
    cohesion_per_ally: 0.05,
    cohesion_cap: 0.30,
    cover_protection_threshold: 0.5,
    // M4 (29 November 2026): men behind walls and in houses hold far better than men in the
    // open (was 0.75).
    cover_loss_multiplier: 0.5,
    morale_recovery_per_second: 1.0,
    recovery_suppression_max: 20.0,
    recovery_quiet_seconds: 5.0,
    shaken_below: 60.0,
    shaken_recover: 70.0,
    // M3: under fire, go to ground sooner (was 60 / 30).
    pinned_above: 40.0,
    pinned_release: 20.0,
    broken_below: 20.0,
    // Provisional: panic spreads over about a second rather than in one tick.
    break_delay_seconds: 1.0,
    rally_morale: 40.0,
    rally_suppression_max: 20.0,
    surrender_range: 15.0,
    surrender_escape_arc_degrees: 60.0,
    flee_edge_distance: 1.0,
    rout_speed_multiplier: 1.4,
    shaken_advance_multiplier: 0.8,
    pinned_cooldown_multiplier: 2.0,
    pinned_move_radius: 5.0,
    suppression_aim_factor: 1.0,
    exertion_aim_factor: 0.6,
    shaken_aim_multiplier: 1.25,
    pinned_aim_multiplier: 1.5,
    exertion_walk_per_second: 0.4,
    exertion_walk_ceiling: 30.0,
    exertion_recovery_per_second: 2.0,
    exertion_move_penalty: 0.3,
    shock_range: 50.0,
};
// Provisional: officers are steadier (ADR 0017 §5).
const MORALE_1914_OFFICER: MoraleSpec = MoraleSpec {
    discipline: 0.8,
    ..MORALE_1914
};
// Provisional 1914 tactical radii (ADR 0016 §2).
const TACTICS_1914: TacticsSpec = TacticsSpec {
    reposition_radius: 10.0,
    fallback_radius: 40.0,
    investigate_max_radius: 250.0,
    // Capped search budget (ADR 0016 §7 amendment): 150, lowered to 60 by option W.
    investigate_max_cost: 60.0,
    threat_moved_distance: 5.0,
    // Half the decision rate while no seen enemy is within 100 m.
    quiet_decision_interval_ticks: 20,
    contact_radius: 100.0,
    stagger_first_decision: true,
    fastest_route_ignores_threats: true,
    // Provisional (ADR 0016 §7 amendment, options P–R).
    reposition_threat_limit: 4,
    reposition_sample_spacing: 2.0,
    decide_on_retarget: false,
    investigate_within_hold_radius: true,
};

const FR_INFANTRY_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_LEBEL, 1),
    (ITEM_8MM_LEBEL, 120),
    (ITEM_LEBEL_BAYONET, 1),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
const DE_INFANTRY_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_GEWEHR_98, 1),
    (ITEM_792_MAUSER, 120),
    (ITEM_SG_98_BAYONET, 1),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
const FR_OFFICER_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_M1892, 1),
    (ITEM_8MM_92, 24),
    (ITEM_SABRE_1882, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 1),
    (ITEM_WATER, 1),
];
const DE_OFFICER_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_C96, 1),
    (ITEM_763_MAUSER, 40),
    (ITEM_DEGEN_1889, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 1),
    (ITEM_WATER, 1),
];

/// Standing 1914 soldier without the prone link (posture specs copy it; avoids const cycles).
const FR_INFANTRY_BASE: UnitSpec = UnitSpec {
    id: "fr-infantry-1914",
    name: "French infantry (1914)",
    max_hp: 100.0,
    speed: 1.4,
    eye_height: 1.6,
    muzzle_height: 1.4,
    body_radius: 0.25,
    body_height: 1.75,
    target_heights: [0.4, 0.9, 1.4],
    spotting_range: 300.0,
    voice_range: 30.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 20.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: FR_INFANTRY_LOADOUT,
    morale: Some(&MORALE_1914),
    prone: None,
    charge_speed_multiplier: 2.2,
    melee_skill: 1.0,
    tactics: &TACTICS_1914,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    // Madder-red trousers and blue greatcoat (provisional).
    conspicuity: 1.25,
};
const DE_INFANTRY_BASE: UnitSpec = UnitSpec {
    id: "de-infantry-1914",
    name: "German infantry (1914)",
    default_loadout: DE_INFANTRY_LOADOUT,
    // Feldgrau (provisional).
    conspicuity: 1.0,
    ..FR_INFANTRY_BASE
};
const FR_OFFICER_BASE: UnitSpec = UnitSpec {
    id: "fr-officer-1914",
    name: "French officer (1914)",
    default_loadout: FR_OFFICER_LOADOUT,
    morale: Some(&MORALE_1914_OFFICER),
    conspicuity: 1.3,
    ..FR_INFANTRY_BASE
};
const DE_OFFICER_BASE: UnitSpec = UnitSpec {
    id: "de-officer-1914",
    name: "German officer (1914)",
    default_loadout: DE_OFFICER_LOADOUT,
    morale: Some(&MORALE_1914_OFFICER),
    conspicuity: 1.05,
    ..DE_INFANTRY_BASE
};

/// Prone posture companion of a standing base spec (ADR 0014 §8, provisional geometry).
const fn prone_posture(base: UnitSpec) -> UnitSpec {
    UnitSpec {
        eye_height: 0.35,
        muzzle_height: 0.30,
        body_height: 0.45,
        target_heights: [0.10, 0.22, 0.35],
        speed: 0.35, // crawl: 1.4 m/s × 0.25
        ..base
    }
}
const fn prone(posture: &'static UnitSpec) -> ProneSpec {
    ProneSpec {
        posture,
        shooter_multiplier: 0.7,
        down_seconds: 1.0,
        up_seconds: 1.5,
    }
}
const FR_INFANTRY_PRONE_POSTURE: UnitSpec = prone_posture(FR_INFANTRY_BASE);
const DE_INFANTRY_PRONE_POSTURE: UnitSpec = prone_posture(DE_INFANTRY_BASE);
const FR_OFFICER_PRONE_POSTURE: UnitSpec = prone_posture(FR_OFFICER_BASE);
const DE_OFFICER_PRONE_POSTURE: UnitSpec = prone_posture(DE_OFFICER_BASE);
const FR_INFANTRY_PRONE: ProneSpec = prone(&FR_INFANTRY_PRONE_POSTURE);
const DE_INFANTRY_PRONE: ProneSpec = prone(&DE_INFANTRY_PRONE_POSTURE);
const FR_OFFICER_PRONE: ProneSpec = prone(&FR_OFFICER_PRONE_POSTURE);
const DE_OFFICER_PRONE: ProneSpec = prone(&DE_OFFICER_PRONE_POSTURE);

pub(crate) const FR_INFANTRY: UnitSpec = UnitSpec {
    prone: Some(&FR_INFANTRY_PRONE),
    ..FR_INFANTRY_BASE
};
pub(crate) const DE_INFANTRY: UnitSpec = UnitSpec {
    prone: Some(&DE_INFANTRY_PRONE),
    ..DE_INFANTRY_BASE
};
pub(crate) const FR_OFFICER: UnitSpec = UnitSpec {
    prone: Some(&FR_OFFICER_PRONE),
    ..FR_OFFICER_BASE
};
pub(crate) const DE_OFFICER: UnitSpec = UnitSpec {
    prone: Some(&DE_OFFICER_PRONE),
    ..DE_OFFICER_BASE
};

/// Healing per medical item (field dressing smaller than the legacy kit).
pub(crate) const FIELD_DRESSING_HEAL: f64 = 10.0;
