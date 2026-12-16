//! Where each resolved doctrine field came from (ADR 0010): `DoctrineSource` (game default,
//! faction, group, or unit), per-field `DoctrineProvenance`, and the resolved unit and group
//! doctrines that analysis returns with it.
//!
//! Invariant: `DoctrineProvenance` has one field per `Doctrine` field, with matching `serde`
//! and `ts-rs` attributes.

use super::{with_doctrine_fields, Doctrine};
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
    pub charge_trigger: DoctrineSource,
    pub entrench_on_hold: DoctrineSource,
}

macro_rules! provenance_game_default {
    ($($field:ident),*) => {
        impl DoctrineProvenance {
            pub fn game_default() -> Self {
                Self {
                    $($field: DoctrineSource::GameDefault),*
                }
            }
        }
    };
}
with_doctrine_fields!(provenance_game_default);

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
