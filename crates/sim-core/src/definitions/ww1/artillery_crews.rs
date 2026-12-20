//! Field artillery personnel. Personal ammunition is separate from the gun's shell reserve.
//! Sidearm selection and personal round counts are provisional.
use super::*;

const TRAINING: &[crate::types::WeaponProficiency] =
    &[crate::types::WeaponProficiency::FieldArtillery];

pub(crate) const FR_GUNNER: UnitSpec = {
    const BASE: UnitSpec = UnitSpec {
        id: "fr-gunner-1914",
        name: "French artillery gunner (1914)",
        default_loadout: &[
            (ITEM_BERTHIER_1892, 1),
            (ITEM_8MM_LEBEL, 30),
            (ITEM_FIELD_DRESSING, 1),
            (ITEM_RATION, 2),
            (ITEM_WATER, 2),
        ],
        default_proficiencies: TRAINING,
        ..FR_INFANTRY_BASE
    };
    const POSTURE: ProneSpec = prone_spec(&prone_posture(BASE), &kneeling_posture(BASE));
    UnitSpec {
        prone: Some(&POSTURE),
        ..BASE
    }
};

pub(crate) const FR_ARTILLERY_OFFICER: UnitSpec = {
    const BASE: UnitSpec = UnitSpec {
        id: "fr-artillery-officer-1914",
        name: "French artillery officer (1914)",
        default_loadout: FR_OFFICER_LOADOUT,
        default_proficiencies: TRAINING,
        ..FR_OFFICER_BASE
    };
    const POSTURE: ProneSpec = prone_spec(&prone_posture(BASE), &kneeling_posture(BASE));
    UnitSpec {
        prone: Some(&POSTURE),
        ..BASE
    }
};

pub(crate) const DE_GUNNER: UnitSpec = {
    const BASE: UnitSpec = UnitSpec {
        id: "de-gunner-1914",
        name: "German artillery gunner (1914)",
        default_loadout: &[
            (ITEM_P08, 1),
            (ITEM_9MM_PARABELLUM, 24),
            (ITEM_FIELD_DRESSING, 1),
            (ITEM_RATION, 2),
            (ITEM_WATER, 2),
        ],
        default_proficiencies: TRAINING,
        ..DE_INFANTRY_BASE
    };
    const POSTURE: ProneSpec = prone_spec(&prone_posture(BASE), &kneeling_posture(BASE));
    UnitSpec {
        prone: Some(&POSTURE),
        ..BASE
    }
};

pub(crate) const DE_ARTILLERY_OFFICER: UnitSpec = {
    const BASE: UnitSpec = UnitSpec {
        id: "de-artillery-officer-1914",
        name: "German artillery officer (1914)",
        default_loadout: DE_OFFICER_LOADOUT,
        default_proficiencies: TRAINING,
        ..DE_OFFICER_BASE
    };
    const POSTURE: ProneSpec = prone_spec(&prone_posture(BASE), &kneeling_posture(BASE));
    UnitSpec {
        prone: Some(&POSTURE),
        ..BASE
    }
};
