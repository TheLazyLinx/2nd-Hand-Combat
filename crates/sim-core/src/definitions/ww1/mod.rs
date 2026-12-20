//! August 1914 catalog (ADR 0016 §5, ADR 0017 §5 and §8, ADR 0028, ADR 0029): French and German
//! infantry, NCOs, officers and heavy-MG teams, rifles, the Berthier carbine, pistols, ammunition,
//! bayonets, blades, field binoculars, and the field dressing. `mod.rs` holds the typed item and
//! weapon IDs and the infantry, NCO and officer loadouts and specs; `mg_crews.rs` the MG team
//! roles; `items.rs` the item tables; `arms.rs` the weapon, bayonet, and blade specs.
//!
//! Invariants:
//! - Physical dimensions and masses follow the sourced table in ADR 0017 §8; ballistic, timing,
//!   morale, and contest values are provisional gameplay calibration (`// Provisional`).
//! - New entries only: legacy `infantry` / `rifle` keep their compressed values.

use super::{
    melee::STANDARD_BUTT_STROKE,
    morale::{kneeling_posture, prone_posture, prone_spec, STANDARD_MORALE},
    BayonetSpec, BladeSpec, Grip, MagazineSpec, MeleeSpec, MoraleSpec, ProneSpec, Reload, UnitSpec,
    WeaponId, WeaponSpec, LINE_INFANTRY_AIM, STANDARD_TACTICS,
};
use crate::{
    inventory::{item_id, ItemId, ItemSpec, ITEM_ENTRENCHING_TOOL, ITEM_RATION, ITEM_WATER},
    types::ItemCategory,
};

mod arms;
mod artillery_crews;
mod items;
mod mg_crews;
pub(crate) use arms::*;
pub(crate) use artillery_crews::*;
pub(crate) use items::*;
pub(crate) use mg_crews::*;

// ------------------------------------------------------------------ IDs
pub(crate) const ITEM_LEBEL: ItemId = item_id("lebel-1886");
pub(crate) const ITEM_8MM_LEBEL: ItemId = item_id("8mm-lebel");
pub(crate) const ITEM_LEBEL_BAYONET: ItemId = item_id("lebel-bayonet");
pub(crate) const ITEM_GEWEHR_98: ItemId = item_id("gewehr-98");
pub(crate) const ITEM_792_MAUSER: ItemId = item_id("792-mauser");
pub(crate) const ITEM_SG_98_BAYONET: ItemId = item_id("sg-98-bayonet");
pub(crate) const ITEM_M1892: ItemId = item_id("m1892-revolver");
pub(crate) const ITEM_8MM_92: ItemId = item_id("8mm-92");
pub(crate) const ITEM_763_MAUSER: ItemId = item_id("763-mauser");
// The private-purchase C96 and the 1916 C96 "Red 9" are no unit's default (ADR 0028), so they
// have no constants; custom loadouts name them by string id, `c96` and `c96-red9`.
pub(crate) const ITEM_9MM_PARABELLUM: ItemId = item_id("9mm-parabellum");
pub(crate) const ITEM_SABRE_1882: ItemId = item_id("sabre-1882");
pub(crate) const ITEM_DEGEN_1889: ItemId = item_id("degen-1889");
pub(crate) const ITEM_FIELD_DRESSING: ItemId = item_id("field-dressing");
pub(crate) const ITEM_P08: ItemId = item_id("p08-luger");
pub(crate) const ITEM_BINOCULARS: ItemId = item_id("binoculars-1914");
pub(crate) const ITEM_BERTHIER_1892: ItemId = item_id("berthier-1892");
/// Number of items in the base 1914 table; the registry places them after the core items.
pub(crate) const ITEM_COUNT: usize = 15;

pub(crate) const WEAPON_LEBEL: WeaponId = WeaponId(1);
pub(crate) const WEAPON_GEWEHR_98: WeaponId = WeaponId(2);
pub(crate) const WEAPON_M1892: WeaponId = WeaponId(3);
pub(crate) const WEAPON_C96: WeaponId = WeaponId(4);
pub(crate) const WEAPON_C96_RED9: WeaponId = WeaponId(5);
pub(crate) const WEAPON_P08: WeaponId = WeaponId(6);
pub(crate) const WEAPON_BERTHIER_1892: WeaponId = WeaponId(7);

// ------------------------------------------------------------------ morale, tactics, prone
// Provisional: officers are steadier (ADR 0017 §5).
const MORALE_1914_OFFICER: MoraleSpec = MoraleSpec {
    discipline: 0.8,
    ..STANDARD_MORALE
};
// Provisional: NCOs (caporal, sergent, Unteroffizier) midway between private and officer
// (ADR 0028).
const MORALE_1914_NCO: MoraleSpec = MoraleSpec {
    discipline: 0.9,
    ..STANDARD_MORALE
};
// National distinctions within ~5–10% (ADR 0032 §5, provisional), from institutional structure,
// not national character. German career NCO cadre: a squad takes the loss of its leader and the
// handover to the next man 10% more steadily.
const DE_LEADER_LOSS_SHOCK: f64 = 9.0;
const MORALE_1914_DE_RIFLEMAN: MoraleSpec = MoraleSpec {
    leader_loss_shock: DE_LEADER_LOSS_SHOCK,
    ..STANDARD_MORALE
};
const MORALE_1914_DE_NCO: MoraleSpec = MoraleSpec {
    leader_loss_shock: DE_LEADER_LOSS_SHOCK,
    ..MORALE_1914_NCO
};
// French assault cohesion: riflemen press a bayonet charge on through a comrade's fall a little
// more surely (+0.10 on the go-on roll).
const MORALE_1914_FR_RIFLEMAN: MoraleSpec = MoraleSpec {
    charge_steadiness: 0.10,
    ..STANDARD_MORALE
};
// Drill (ADR 0026 §5, ADR 0032 §5): the German long-service NCO cadre keeps the bolt working a
// little better under fire.
const FR_DRILL: f64 = 0.83;
const DE_DRILL: f64 = 0.88;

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
    (ITEM_BINOCULARS, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 1),
    (ITEM_WATER, 1),
];
// Pistole 08 (ADR 0028): the C96 was private purchase in 1914.
const DE_OFFICER_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_P08, 1),
    (ITEM_9MM_PARABELLUM, 24),
    (ITEM_DEGEN_1889, 1),
    (ITEM_BINOCULARS, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 1),
    (ITEM_WATER, 1),
];

const HEAVY_MG_PROFICIENCIES: &[crate::types::WeaponProficiency] =
    &[crate::types::WeaponProficiency::HeavyMg];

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
    aim: Some(&LINE_INFANTRY_AIM),
    drill: FR_DRILL,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: FR_INFANTRY_LOADOUT,
    morale: Some(&MORALE_1914_FR_RIFLEMAN),
    prone: None,
    charge_speed_multiplier: 2.2,
    melee_skill: 1.0,
    tactics: &STANDARD_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    // Madder-red trousers and blue greatcoat (provisional).
    conspicuity: 1.25,
    wounds: Some(&crate::wounds::STANDARD_WOUNDS),
    default_proficiencies: &[],
};
const DE_INFANTRY_BASE: UnitSpec = UnitSpec {
    id: "de-infantry-1914",
    name: "German infantry (1914)",
    default_loadout: DE_INFANTRY_LOADOUT,
    // Feldgrau (provisional).
    conspicuity: 1.0,
    drill: DE_DRILL,
    morale: Some(&MORALE_1914_DE_RIFLEMAN),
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
// Squad leaders (ADR 0028): the rifleman's kit and body with NCO steadiness.
const FR_NCO_BASE: UnitSpec = UnitSpec {
    id: "fr-nco-1914",
    name: "French NCO (caporal / sergent, 1914)",
    morale: Some(&MORALE_1914_NCO),
    ..FR_INFANTRY_BASE
};
const DE_NCO_BASE: UnitSpec = UnitSpec {
    id: "de-nco-1914",
    name: "German NCO (Unteroffizier, 1914)",
    morale: Some(&MORALE_1914_DE_NCO),
    ..DE_INFANTRY_BASE
};

/// The NCO definition that leads a squad of `rifleman`s, or `rifleman` itself when the nation has
/// none (the generic infantry).
pub(crate) fn nco_of(rifleman: &str) -> &str {
    match rifleman {
        "fr-infantry-1914" => FR_NCO_BASE.id,
        "de-infantry-1914" => DE_NCO_BASE.id,
        other => other,
    }
}

const FR_INFANTRY_PRONE_POSTURE: UnitSpec = prone_posture(FR_INFANTRY_BASE);
const FR_INFANTRY_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_INFANTRY_BASE);
const DE_INFANTRY_PRONE_POSTURE: UnitSpec = prone_posture(DE_INFANTRY_BASE);
const DE_INFANTRY_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_INFANTRY_BASE);
const FR_OFFICER_PRONE_POSTURE: UnitSpec = prone_posture(FR_OFFICER_BASE);
const FR_OFFICER_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_OFFICER_BASE);
const DE_OFFICER_PRONE_POSTURE: UnitSpec = prone_posture(DE_OFFICER_BASE);
const DE_OFFICER_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_OFFICER_BASE);
const FR_NCO_PRONE_POSTURE: UnitSpec = prone_posture(FR_NCO_BASE);
const FR_NCO_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_NCO_BASE);
const DE_NCO_PRONE_POSTURE: UnitSpec = prone_posture(DE_NCO_BASE);
const DE_NCO_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_NCO_BASE);
const FR_INFANTRY_PRONE: ProneSpec =
    prone_spec(&FR_INFANTRY_PRONE_POSTURE, &FR_INFANTRY_KNEELING_POSTURE);
const DE_INFANTRY_PRONE: ProneSpec =
    prone_spec(&DE_INFANTRY_PRONE_POSTURE, &DE_INFANTRY_KNEELING_POSTURE);
const FR_OFFICER_PRONE: ProneSpec =
    prone_spec(&FR_OFFICER_PRONE_POSTURE, &FR_OFFICER_KNEELING_POSTURE);
const DE_OFFICER_PRONE: ProneSpec =
    prone_spec(&DE_OFFICER_PRONE_POSTURE, &DE_OFFICER_KNEELING_POSTURE);
const FR_NCO_PRONE: ProneSpec = prone_spec(&FR_NCO_PRONE_POSTURE, &FR_NCO_KNEELING_POSTURE);
const DE_NCO_PRONE: ProneSpec = prone_spec(&DE_NCO_PRONE_POSTURE, &DE_NCO_KNEELING_POSTURE);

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
pub(crate) const FR_NCO: UnitSpec = UnitSpec {
    prone: Some(&FR_NCO_PRONE),
    ..FR_NCO_BASE
};
pub(crate) const DE_NCO: UnitSpec = UnitSpec {
    prone: Some(&DE_NCO_PRONE),
    ..DE_NCO_BASE
};

/// The 1914 unit specs, in catalog order (later additions last).
pub(crate) const UNITS: [&UnitSpec; 17] = [
    &FR_INFANTRY,
    &DE_INFANTRY,
    &FR_OFFICER,
    &DE_OFFICER,
    &FR_MG_CREW,
    &DE_MG_CREW,
    &FR_NCO,
    &DE_NCO,
    &FR_MG_LEADER,
    &FR_MG_AIDE,
    &FR_MG_AMMO,
    &DE_MG_LEADER,
    &DE_MG_AMMO,
    &FR_GUNNER,
    &DE_GUNNER,
    &FR_ARTILLERY_OFFICER,
    &DE_ARTILLERY_OFFICER,
];

/// Healing per medical item (field dressing restores +15 condition and stops bleeding; ADR 0023 §3).
pub(crate) const FIELD_DRESSING_HEAL: f64 = 15.0;
