//! 1914 heavy-MG teams of five (ADR 0029, amending ADR 0022 §2): the role specs and the order a
//! team is listed in.
//!
//! - German MG 08 team: *Gewehrführer* (observes the fall of shot with binoculars), gunner and
//!   helper (trained on heavy MGs), and two ammunition bearers with belts. All carry the Pistole 08;
//!   the gun's close protection is the infantry it supports, as in 1914.
//! - French St-Étienne team: *caporal chef de pièce*, *tireur* and *chargeur* (trained, revolvers),
//!   *aide-chargeur* (trained) and one *pourvoyeur* with ammunition. The aide-chargeur's and
//!   pourvoyeur's Berthier carbines are provisional until a source confirms issue to MG crews.
//!
//! Invariant: a team lists its roles leader first, then gunner, loader and the rest; crew
//! assignment still picks gunner and loader by proficiency and distance (`mounts/crew`), so a
//! fallen gunner is replaced by his loader, then by the next trained man, then by anyone.

use super::*;

const DE_MG_LEADER_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_P08, 1),
    (ITEM_9MM_PARABELLUM, 24),
    (ITEM_BINOCULARS, 1),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
const DE_MG_CREW_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_P08, 1),
    (ITEM_9MM_PARABELLUM, 24),
    (ITEM_792_MAUSER, 250),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
// Provisional: two 250-round belt boxes.
const DE_MG_AMMO_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_P08, 1),
    (ITEM_9MM_PARABELLUM, 24),
    (ITEM_792_MAUSER, 500),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
const FR_MG_LEADER_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_M1892, 1),
    (ITEM_8MM_92, 24),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
const FR_MG_CREW_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_M1892, 1),
    (ITEM_8MM_92, 24),
    (ITEM_8MM_LEBEL, 144),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
// Provisional (Berthier): the strips he carries feed both his carbine and the gun.
const FR_MG_AIDE_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_BERTHIER_1892, 1),
    (ITEM_8MM_LEBEL, 144),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];
// Provisional (Berthier; twelve 24-round strips).
const FR_MG_AMMO_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_BERTHIER_1892, 1),
    (ITEM_8MM_LEBEL, 288),
    (ITEM_FIELD_DRESSING, 1),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

const DE_MG_LEADER_BASE: UnitSpec = UnitSpec {
    id: "de-mg-leader-1914",
    name: "German MG leader (Gewehrführer, 1914)",
    default_loadout: DE_MG_LEADER_LOADOUT,
    morale: Some(&MORALE_1914_DE_NCO),
    ..DE_INFANTRY_BASE
};
const DE_MG_CREW_BASE: UnitSpec = UnitSpec {
    id: "de-mg-crew-1914",
    name: "German MG gunner / helper (1914)",
    default_loadout: DE_MG_CREW_LOADOUT,
    default_proficiencies: HEAVY_MG_PROFICIENCIES,
    ..DE_INFANTRY_BASE
};
const DE_MG_AMMO_BASE: UnitSpec = UnitSpec {
    id: "de-mg-ammo-1914",
    name: "German MG ammunition bearer (1914)",
    default_loadout: DE_MG_AMMO_LOADOUT,
    ..DE_INFANTRY_BASE
};
const FR_MG_LEADER_BASE: UnitSpec = UnitSpec {
    id: "fr-mg-leader-1914",
    name: "French MG chef de pièce (caporal, 1914)",
    default_loadout: FR_MG_LEADER_LOADOUT,
    morale: Some(&MORALE_1914_NCO),
    ..FR_INFANTRY_BASE
};
const FR_MG_CREW_BASE: UnitSpec = UnitSpec {
    id: "fr-mg-crew-1914",
    name: "French MG tireur / chargeur (1914)",
    default_loadout: FR_MG_CREW_LOADOUT,
    default_proficiencies: HEAVY_MG_PROFICIENCIES,
    ..FR_INFANTRY_BASE
};
const FR_MG_AIDE_BASE: UnitSpec = UnitSpec {
    id: "fr-mg-aide-1914",
    name: "French MG aide-chargeur (1914)",
    default_loadout: FR_MG_AIDE_LOADOUT,
    default_proficiencies: HEAVY_MG_PROFICIENCIES,
    ..FR_INFANTRY_BASE
};
const FR_MG_AMMO_BASE: UnitSpec = UnitSpec {
    id: "fr-mg-ammo-1914",
    name: "French MG pourvoyeur (1914)",
    default_loadout: FR_MG_AMMO_LOADOUT,
    ..FR_INFANTRY_BASE
};

const DE_MG_LEADER_PRONE_POSTURE: UnitSpec = prone_posture(DE_MG_LEADER_BASE);
const DE_MG_LEADER_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_MG_LEADER_BASE);
const DE_MG_CREW_PRONE_POSTURE: UnitSpec = prone_posture(DE_MG_CREW_BASE);
const DE_MG_CREW_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_MG_CREW_BASE);
const DE_MG_AMMO_PRONE_POSTURE: UnitSpec = prone_posture(DE_MG_AMMO_BASE);
const DE_MG_AMMO_KNEELING_POSTURE: UnitSpec = kneeling_posture(DE_MG_AMMO_BASE);
const FR_MG_LEADER_PRONE_POSTURE: UnitSpec = prone_posture(FR_MG_LEADER_BASE);
const FR_MG_LEADER_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_MG_LEADER_BASE);
const FR_MG_CREW_PRONE_POSTURE: UnitSpec = prone_posture(FR_MG_CREW_BASE);
const FR_MG_CREW_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_MG_CREW_BASE);
const FR_MG_AIDE_PRONE_POSTURE: UnitSpec = prone_posture(FR_MG_AIDE_BASE);
const FR_MG_AIDE_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_MG_AIDE_BASE);
const FR_MG_AMMO_PRONE_POSTURE: UnitSpec = prone_posture(FR_MG_AMMO_BASE);
const FR_MG_AMMO_KNEELING_POSTURE: UnitSpec = kneeling_posture(FR_MG_AMMO_BASE);
const DE_MG_LEADER_PRONE: ProneSpec =
    prone_spec(&DE_MG_LEADER_PRONE_POSTURE, &DE_MG_LEADER_KNEELING_POSTURE);
const DE_MG_CREW_PRONE: ProneSpec =
    prone_spec(&DE_MG_CREW_PRONE_POSTURE, &DE_MG_CREW_KNEELING_POSTURE);
const DE_MG_AMMO_PRONE: ProneSpec =
    prone_spec(&DE_MG_AMMO_PRONE_POSTURE, &DE_MG_AMMO_KNEELING_POSTURE);
const FR_MG_LEADER_PRONE: ProneSpec =
    prone_spec(&FR_MG_LEADER_PRONE_POSTURE, &FR_MG_LEADER_KNEELING_POSTURE);
const FR_MG_CREW_PRONE: ProneSpec =
    prone_spec(&FR_MG_CREW_PRONE_POSTURE, &FR_MG_CREW_KNEELING_POSTURE);
const FR_MG_AIDE_PRONE: ProneSpec =
    prone_spec(&FR_MG_AIDE_PRONE_POSTURE, &FR_MG_AIDE_KNEELING_POSTURE);
const FR_MG_AMMO_PRONE: ProneSpec =
    prone_spec(&FR_MG_AMMO_PRONE_POSTURE, &FR_MG_AMMO_KNEELING_POSTURE);

pub(crate) const DE_MG_LEADER: UnitSpec = UnitSpec {
    prone: Some(&DE_MG_LEADER_PRONE),
    ..DE_MG_LEADER_BASE
};
pub(crate) const DE_MG_CREW: UnitSpec = UnitSpec {
    prone: Some(&DE_MG_CREW_PRONE),
    ..DE_MG_CREW_BASE
};
pub(crate) const DE_MG_AMMO: UnitSpec = UnitSpec {
    prone: Some(&DE_MG_AMMO_PRONE),
    ..DE_MG_AMMO_BASE
};
pub(crate) const FR_MG_LEADER: UnitSpec = UnitSpec {
    prone: Some(&FR_MG_LEADER_PRONE),
    ..FR_MG_LEADER_BASE
};
pub(crate) const FR_MG_CREW: UnitSpec = UnitSpec {
    prone: Some(&FR_MG_CREW_PRONE),
    ..FR_MG_CREW_BASE
};
pub(crate) const FR_MG_AIDE: UnitSpec = UnitSpec {
    prone: Some(&FR_MG_AIDE_PRONE),
    ..FR_MG_AIDE_BASE
};
pub(crate) const FR_MG_AMMO: UnitSpec = UnitSpec {
    prone: Some(&FR_MG_AMMO_PRONE),
    ..FR_MG_AMMO_BASE
};

/// The German MG 08 team's unit definitions: Gewehrführer, gunner, helper, two ammunition bearers.
pub(crate) const DE_MG_TEAM: [&str; 5] = [
    DE_MG_LEADER.id,
    DE_MG_CREW.id,
    DE_MG_CREW.id,
    DE_MG_AMMO.id,
    DE_MG_AMMO.id,
];
/// The French St-Étienne team's unit definitions: chef de pièce, tireur, chargeur,
/// aide-chargeur, pourvoyeur.
pub(crate) const FR_MG_TEAM: [&str; 5] = [
    FR_MG_LEADER.id,
    FR_MG_CREW.id,
    FR_MG_CREW.id,
    FR_MG_AIDE.id,
    FR_MG_AMMO.id,
];
