//! Weapon specifications and their compact `WeaponId` lookup table.
//!
//! Invariants:
//! - `WEAPONS` is composed once, in order, from `WEAPON_PARTS`; test weapons are the last part, so
//!   production `WeaponId`s are the same in test and release builds.
//! - `WeaponId`s are explicit indices: item specs name their weapon and weapon specs name their
//!   ammunition and bayonet items, so deriving both kinds of ID by lookup would be a const cycle.
//!   A compile-time check ties every `WEAPON_*` constant to its spec's string ID instead.

use super::*;
use crate::ballistics::Ballistics;
use crate::const_table::{join, part_total, str_eq};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WeaponId(pub(super) usize);

pub(crate) const WEAPON_RIFLE: WeaponId = WeaponId(0);

#[derive(Debug)]
pub(crate) struct WeaponSpec {
    pub id: &'static str,
    pub range: f64,
    pub max_range: f64,
    pub damage: f64,
    /// Mechanical spread of the weapon and ammunition (50%-circle diameter in MOA).
    pub dispersion_moa: f64,
    pub ammo_item: ItemId,
    pub cooldown: f64,
    /// Shooter-term dispersion multiplier applied while moving (still 1.0 in Phase 9).
    pub moving_fire_multiplier: f64,
    /// Close-combat mode without a bayonet (butt stroke); `None` = cannot strike (ADR 0015).
    pub melee: Option<MeleeSpec>,
    /// Bayonet items that fix onto this weapon (ADR 0015).
    pub compatible_bayonets: &'static [ItemId],
    /// Magazine and reload model (ADR 0016 §3); `None` draws rounds from carried ammunition.
    pub magazine: Option<MagazineSpec>,
    /// How quickly the weapon comes onto a target: multiplies line-up time (ADR 0026 §2).
    pub line_up_factor: f64,
    /// Best shooter spread its sights allow (50%-circle diameter, MOA; ADR 0026 §2).
    pub sight_floor_moa: f64,
    /// Exterior ballistics and sights (ADR 0030); `None` fires a straight ray.
    pub ballistics: Option<Ballistics>,
}

/// Stripped-down generic service rifle (Sprint E Phase 21a, decision E9): modeled on the 1914
/// French Lebel — 8-round tube magazine reloaded one cartridge at a time, 3.5 s bolt cycle,
/// butt stroke, and compatible standard bayonet.
pub(super) const RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "rifle",
    range: 400.0,
    max_range: 800.0,
    damage: 55.0,
    dispersion_moa: 4.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 3.5,
    moving_fire_multiplier: 2.5,
    melee: Some(melee::STANDARD_BUTT_STROKE),
    compatible_bayonets: &[ITEM_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 8,
        reload: Reload::PerRound {
            seconds: 2.0,
            setup_seconds: 0.0,
        },
    }),
    // Neutral line-up; the shooter's 10 MOA training floor sets the best spread.
    line_up_factor: 1.0,
    sight_floor_moa: 0.0,
    // Generic weapon: no ballistic data, so its rounds fly straight (ADR 0030 §5).
    ballistics: None,
};

#[cfg(test)]
const TEST_WEAPONS: &[&WeaponSpec] = &super::test_specs::TEST_WEAPONS;
#[cfg(not(test))]
const TEST_WEAPONS: &[&WeaponSpec] = &[];

/// The weapon table's parts in `WeaponId` order.
const WEAPON_PARTS: &[&[&WeaponSpec]] = &[&[&RIFLE_SPEC], &ww1::WEAPONS, TEST_WEAPONS];

pub(super) const WEAPONS: [&WeaponSpec; part_total(WEAPON_PARTS)] = join(WEAPON_PARTS);

/// True when `id` indexes the weapon whose string ID is `name` (for compile-time checks).
pub(super) const fn names(id: WeaponId, name: &str) -> bool {
    id.0 < WEAPONS.len() && str_eq(WEAPONS[id.0].id, name)
}

const _: () = {
    assert!(names(WEAPON_RIFLE, "rifle"));
    assert!(names(ww1::WEAPON_LEBEL, "lebel-1886"));
    assert!(names(ww1::WEAPON_GEWEHR_98, "gewehr-98"));
    assert!(names(ww1::WEAPON_M1892, "m1892-revolver"));
    assert!(names(ww1::WEAPON_C96, "c96"));
    assert!(names(ww1::WEAPON_C96_RED9, "c96-red9"));
    assert!(names(ww1::WEAPON_P08, "p08-luger"));
    assert!(names(ww1::WEAPON_BERTHIER_1892, "berthier-1892"));
};

#[inline]
pub(crate) fn weapon_spec(id: WeaponId) -> &'static WeaponSpec {
    WEAPONS[id.0]
}
