use crate::{
    definitions::TUNING,
    types::{ItemUseKind, ItemUseProperties},
};
use std::collections::BTreeMap;
pub(crate) const BLAST_RADIUS: f64 = TUNING.blast_radius;
pub(crate) const BLAST_HEIGHT: f64 = TUNING.grenade_blast_height;
pub(crate) const GRENADE_DAMAGE: f64 = TUNING.grenade_damage;
pub(crate) const GRENADE_COOLDOWN_SECONDS: f64 = TUNING.grenade_cooldown_seconds;
pub(crate) const GRENADE_THROW_DISPERSION_MOA: f64 = TUNING.grenade_throw_dispersion_moa;
pub(crate) const MEDICAL_HEAL: f64 = TUNING.medical_heal;
pub(crate) const NEED_USE_THRESHOLD: f64 = TUNING.need_use_threshold;
pub(crate) const NEED_RESTORE: f64 = TUNING.need_restore;
pub(crate) fn catalog() -> BTreeMap<String, ItemUseProperties> {
    let mut result = BTreeMap::new();
    result.insert(
        "frag-grenade".into(),
        ItemUseProperties {
            blast_radius: Some(BLAST_RADIUS),
            damage: Some(GRENADE_DAMAGE),
            cooldown_seconds: Some(GRENADE_COOLDOWN_SECONDS),
            throw_dispersion_moa: Some(GRENADE_THROW_DISPERSION_MOA),
            ..ItemUseProperties::new(ItemUseKind::Grenade)
        },
    );
    result.insert(
        "medical-supply".into(),
        ItemUseProperties {
            heal_amount: Some(MEDICAL_HEAL),
            ..ItemUseProperties::new(ItemUseKind::Medical)
        },
    );
    for (id, kind) in [
        ("ration", ItemUseKind::Ration),
        ("water", ItemUseKind::Water),
    ] {
        result.insert(
            id.into(),
            ItemUseProperties {
                restore_amount: Some(NEED_RESTORE),
                use_threshold: Some(NEED_USE_THRESHOLD),
                ..ItemUseProperties::new(kind)
            },
        );
    }
    result
}
