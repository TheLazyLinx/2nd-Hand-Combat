//! Where each resolved doctrine field came from (ADR 0010): `DoctrineSource` (game default,
//! faction, group, or unit), per-field `DoctrineProvenance`, and the resolved unit and group
//! doctrines that analysis returns with it.
//!
//! Invariant: `DoctrineProvenance` has one field per `Doctrine` field, with matching `serde`
//! and `ts-rs` attributes.

use super::Doctrine;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DoctrineSource {
    GameDefault,
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Faction {
        faction_id: u32,
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Group {
        group_id: u32,
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Unit {
        unit_id: u32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct DoctrineProvenance {
    pub engagement_distance: DoctrineSource,
    pub fallback_hp: DoctrineSource,
    pub position_preference: DoctrineSource,
    pub route_preference: DoctrineSource,
    pub grenades: DoctrineSource,
    pub medical: DoctrineSource,
    pub out_of_ammo_behavior: DoctrineSource,
    pub fire_while_moving: DoctrineSource,
    pub mission: DoctrineSource,
    pub charge_distance: DoctrineSource,
    pub bayonet: DoctrineSource,
    pub max_shooters_per_target: DoctrineSource,
    pub fire_at_suspected: DoctrineSource,
    pub formation: DoctrineSource,
    pub formation_spacing: DoctrineSource,
    pub formation_over_cover: DoctrineSource,
    pub fire_discipline: DoctrineSource,
    pub initiative: DoctrineSource,
    pub deployment_inertia: DoctrineSource,
    pub fire_posture: DoctrineSource,
    pub fire_while_rushing: DoctrineSource,
    pub fire_tempo: DoctrineSource,
    pub tempo_latitude: DoctrineSource,
}

impl DoctrineProvenance {
    pub fn game_default() -> Self {
        Self {
            engagement_distance: DoctrineSource::GameDefault,
            fallback_hp: DoctrineSource::GameDefault,
            position_preference: DoctrineSource::GameDefault,
            route_preference: DoctrineSource::GameDefault,
            grenades: DoctrineSource::GameDefault,
            medical: DoctrineSource::GameDefault,
            out_of_ammo_behavior: DoctrineSource::GameDefault,
            fire_while_moving: DoctrineSource::GameDefault,
            mission: DoctrineSource::GameDefault,
            charge_distance: DoctrineSource::GameDefault,
            bayonet: DoctrineSource::GameDefault,
            max_shooters_per_target: DoctrineSource::GameDefault,
            fire_at_suspected: DoctrineSource::GameDefault,
            formation: DoctrineSource::GameDefault,
            formation_spacing: DoctrineSource::GameDefault,
            formation_over_cover: DoctrineSource::GameDefault,
            fire_discipline: DoctrineSource::GameDefault,
            initiative: DoctrineSource::GameDefault,
            deployment_inertia: DoctrineSource::GameDefault,
            fire_posture: DoctrineSource::GameDefault,
            fire_while_rushing: DoctrineSource::GameDefault,
            fire_tempo: DoctrineSource::GameDefault,
            tempo_latitude: DoctrineSource::GameDefault,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ResolvedUnitDoctrine {
    pub unit_id: u32,
    pub effective: Doctrine,
    pub provenance: DoctrineProvenance,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ResolvedGroupDoctrine {
    pub group_id: u32,
    pub effective: Doctrine,
    pub provenance: DoctrineProvenance,
}
