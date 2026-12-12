//! 1914 weapon, bayonet, and blade specs. Ballistic, timing, and contest values are provisional.

use super::*;

// ------------------------------------------------------------------ weapons
// Provisional ballistic and timing values (ADR 0016 §5, ADR 0017 §5).
pub(crate) const LEBEL: WeaponSpec = WeaponSpec {
    id: "lebel-1886",
    range: 400.0,
    max_range: 800.0,
    damage: 55.0,
    dispersion_moa: 4.0,
    ammo_item: ITEM_8MM_LEBEL,
    cooldown: 3.5,
    moving_fire_multiplier: 2.5,
    melee: Some(STANDARD_BUTT_STROKE),
    compatible_bayonets: &[ITEM_LEBEL_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 8,
        reload: Reload::PerRound {
            seconds: 2.0,
            setup_seconds: 0.0,
        },
    }),
    // Quicker to line up (ADR 0026 §2, provisional). Both rifles' sights allow the training
    // floor: a tighter G98 floor gave it 84–98% of rifle duels at 200 m and beyond (Phase 42).
    line_up_factor: 0.85,
    sight_floor_moa: 10.0,
};
pub(crate) const GEWEHR_98: WeaponSpec = WeaponSpec {
    id: "gewehr-98",
    line_up_factor: 1.0,
    sight_floor_moa: 10.0,
    ammo_item: ITEM_792_MAUSER,
    cooldown: 2.7,
    compatible_bayonets: &[ITEM_SG_98_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 5,
        reload: Reload::Clip {
            rounds: 5,
            seconds: 4.5,
            single_round_seconds: Some(2.0),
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
    moving_fire_multiplier: 1.5,
    melee: None,
    compatible_bayonets: &[],
    magazine: Some(MagazineSpec {
        capacity: 6,
        reload: Reload::PerRound {
            seconds: 1.5,
            setup_seconds: 2.0,
        },
    }),
    // Handguns point quickly but their short sight radius limits precision (provisional).
    line_up_factor: 0.7,
    sight_floor_moa: 30.0,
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
            single_round_seconds: None,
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
// Pistole 08 (Luger), the standard 1914 German officer and MG-crew sidearm (ADR 0028). Its
// 8-round detachable box is changed whole, modelled as an 8-round charger into an empty pistol.
// Short 100 mm barrel: revolver-like reach. Ballistic and timing values provisional.
pub(crate) const P08: WeaponSpec = WeaponSpec {
    id: "p08-luger",
    max_range: 350.0,
    damage: 40.0,
    ammo_item: ITEM_9MM_PARABELLUM,
    cooldown: 0.8,
    magazine: Some(MagazineSpec {
        capacity: 8,
        reload: Reload::Clip {
            rounds: 8,
            seconds: 3.0,
            single_round_seconds: None,
        },
    }),
    ..M1892
};
// Mousqueton Berthier Mle 1892 (ADR 0028): 3-round Mannlicher en-bloc clip, which loads only into
// an empty magazine and cannot be topped up. Mass, length and clip confirmed; range, spread and
// reload time provisional. No bayonet: the catalog has none that fits it.
pub(crate) const BERTHIER_1892: WeaponSpec = WeaponSpec {
    id: "berthier-1892",
    range: 300.0,
    max_range: 600.0,
    dispersion_moa: 5.0,
    compatible_bayonets: &[],
    magazine: Some(MagazineSpec {
        capacity: 3,
        reload: Reload::Clip {
            rounds: 3,
            seconds: 3.0,
            single_round_seconds: None,
        },
    }),
    line_up_factor: 0.8,
    ..LEBEL
};

// ------------------------------------------------------------------ bayonets and blades
// Provisional contest values; lengths from ADR 0017 §8.
pub(super) const LEBEL_BAYONET: BayonetSpec = BayonetSpec {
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
pub(super) const SG_98_BAYONET: BayonetSpec = BayonetSpec {
    item: ITEM_SG_98_BAYONET,
    overall_length_mm: 650,
    ..LEBEL_BAYONET
};
pub(crate) const BAYONETS: [&BayonetSpec; 2] = [&LEBEL_BAYONET, &SG_98_BAYONET];

/// The 1914 weapons in `WeaponId` order (`WEAPON_LEBEL` through `WEAPON_BERTHIER_1892`).
pub(crate) const WEAPONS: [&WeaponSpec; 7] = [
    &LEBEL,
    &GEWEHR_98,
    &M1892,
    &C96,
    &C96_RED9,
    &P08,
    &BERTHIER_1892,
];

pub(super) const SABRE_1882: BladeSpec = BladeSpec {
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
pub(super) const DEGEN_1889: BladeSpec = BladeSpec {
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
