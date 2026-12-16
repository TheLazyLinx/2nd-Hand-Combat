//! Wire doctrine (ADR 0010): the flat resolved `Doctrine` the simulation reads, sparse
//! `DoctrineOverrides` set on factions, groups, and units, per-field `DoctrineProvenance`, and the
//! resolved unit and group doctrines returned by analysis. The policy enums and editor rules
//! live in `doctrine_options.rs`; provenance and the resolved doctrines in
//! `doctrine_provenance.rs`.
//!
//! Invariant: every field carries matching `serde` and `ts-rs` attributes; new fields default so
//! older scenarios keep loading.

use super::doctrine_options::*;
use serde::{Deserialize, Serialize};

/// Calls `$m!` with every `Doctrine` field name, in declaration order: the one list behind
/// `apply_overrides`, `from_doctrine`, `is_empty`, `DoctrineProvenance::game_default`, and
/// `groups::inherit::apply_with_provenance` (review 2026-12-09, remediation PR 2). Each generated
/// function destructures or builds its struct without `..`, so a field added to `Doctrine`,
/// `DoctrineOverrides`, or `DoctrineProvenance` but not here fails to compile.
macro_rules! with_doctrine_fields {
    ($m:ident) => {
        $m! {
            engagement_distance,
            fallback_hp,
            position_preference,
            route_preference,
            grenades,
            medical,
            out_of_ammo_behavior,
            fire_while_moving,
            mission,
            charge_distance,
            bayonet,
            max_shooters_per_target,
            fire_at_suspected,
            formation,
            formation_spacing,
            formation_over_cover,
            fire_discipline,
            initiative,
            deployment_inertia,
            fire_posture,
            fire_while_rushing,
            fire_tempo,
            tempo_latitude,
            charge_trigger,
            entrench_on_hold
        }
    };
}
pub(crate) use with_doctrine_fields;

fn default_deployment_inertia() -> f64 {
    1.0
}

fn default_fire_while_rushing() -> bool {
    true
}

fn default_entrench_on_hold() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Doctrine {
    pub engagement_distance: f64,
    pub fallback_hp: f64,
    pub position_preference: PositionPreference,
    pub route_preference: RoutePreference,
    #[serde(default)]
    pub grenades: GrenadeDoctrine,
    #[serde(default)]
    pub medical: MedicalDoctrine,
    #[serde(default)]
    pub out_of_ammo_behavior: OutOfAmmoBehavior,
    #[serde(default)]
    pub fire_while_moving: bool,
    // Patrol (default, pre-v5 behaviour) or Hold near the placement (ADR 0014 §9, schema v5).
    #[serde(default)]
    pub mission: Mission,
    // Charge when the nearest known enemy is within this many metres; 0 = never (ADR 0015).
    #[serde(default)]
    pub charge_distance: f64,
    // When to fix a bayonet (ADR 0015).
    #[serde(default)]
    pub bayonet: BayonetPolicy,
    // Spread fire once this many friends in voice range are already firing at a target;
    // 0 = no limit (pre-existing behaviour). Schema v5, Sprint D Phase 17.
    #[serde(default)]
    pub max_shooters_per_target: u32,
    // Allow opportunistic beaten-zone fire at unexpired Seen/Reported threat memories when no
    // direct target is visible; default off (ADR 0019, portable in schema v6).
    #[serde(default)]
    pub fire_at_suspected: bool,
    // Squad geometric posture; `loose` preserves individual movement (ADR 0018, portable in v6).
    #[serde(default)]
    pub formation: Formation,
    // Explicit lateral/file spacing override in metres; 0 = formation catalog default (ADR 0018).
    #[serde(default)]
    pub formation_spacing: f64,
    // Hold formation slot under fire while Steady/Shaken instead of scattering to cover (ADR 0018).
    #[serde(default)]
    pub formation_over_cover: bool,
    // Individual `atWill` fire vs. synchronized squad `volley` cadence (ADR 0018).
    #[serde(default)]
    pub fire_discipline: FireDiscipline,
    // `high` = autonomous decisions; `low` = wait on acting leader within voice range (ADR 0018).
    #[serde(default)]
    pub initiative: Initiative,
    // Multiplier scaling formation-change and wheeling reorganization time; 1.0 = standard 1914 drill.
    #[serde(default = "default_deployment_inertia")]
    pub deployment_inertia: f64,
    // Posture when stopped to fight: `auto` takes the lowest that still sees the threat (ADR 0025).
    #[serde(default)]
    pub fire_posture: FirePosture,
    // A soldier lying down between rushes under fire shoots from there (ADR 0025 §6); this is
    // separate from `fire_while_moving`, which governs shooting on the move.
    #[serde(default = "default_fire_while_rushing")]
    pub fire_while_rushing: bool,
    // How long each shot is aimed, and how far a soldier may depart from it (ADR 0026 §3).
    #[serde(default)]
    pub fire_tempo: FireTempo,
    #[serde(default)]
    pub tempo_latitude: TempoLatitude,
    // Charge on `charge_distance` alone, or also wait for fire superiority (ADR 0032 §1).
    #[serde(default)]
    pub charge_trigger: ChargeTrigger,
    // A soldier with an entrenching tool digs a rifle pit while holding (ADR 0031 §5, ADR 0032 §2);
    // `false` keeps him from digging.
    #[serde(default = "default_entrench_on_hold")]
    pub entrench_on_hold: bool,
}

/// Partial doctrine overrides applied at faction, group, or unit level (ADR 0010).
/// Top-level fields are individually overridable; `grenades` and `medical` override as whole sub-structures.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct DoctrineOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub engagement_distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fallback_hp: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub position_preference: Option<PositionPreference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub route_preference: Option<RoutePreference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub grenades: Option<GrenadeDoctrine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub medical: Option<MedicalDoctrine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub out_of_ammo_behavior: Option<OutOfAmmoBehavior>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_while_moving: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub mission: Option<Mission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub charge_distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub bayonet: Option<BayonetPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub max_shooters_per_target: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_at_suspected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub formation: Option<Formation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub formation_spacing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub formation_over_cover: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_discipline: Option<FireDiscipline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub initiative: Option<Initiative>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub deployment_inertia: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_posture: Option<FirePosture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_while_rushing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub fire_tempo: Option<FireTempo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub tempo_latitude: Option<TempoLatitude>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub charge_trigger: Option<ChargeTrigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub entrench_on_hold: Option<bool>,
}

macro_rules! doctrine_override_impls {
    ($($field:ident),*) => {
        impl Doctrine {
            /// Applies partial doctrine overrides onto this concrete doctrine in place.
            pub fn apply_overrides(&mut self, overrides: &DoctrineOverrides) {
                let DoctrineOverrides { $($field),* } = overrides;
                $(
                    if let Some(v) = $field {
                        self.$field = v.clone();
                    }
                )*
            }
        }

        impl DoctrineOverrides {
            pub fn from_doctrine(doctrine: &Doctrine) -> Self {
                let Doctrine { $($field),* } = doctrine;
                Self {
                    $($field: Some($field.clone())),*
                }
            }

            pub fn is_empty(&self) -> bool {
                let Self { $($field),* } = self;
                true $(&& $field.is_none())*
            }

            /// Sets every field `other` sets and keeps the rest, as applying a doctrine preset
            /// does (ADR 0018 §7).
            pub fn merge(&mut self, other: &DoctrineOverrides) {
                let DoctrineOverrides { $($field),* } = other;
                $(
                    if let Some(v) = $field {
                        self.$field = Some(v.clone());
                    }
                )*
            }
        }
    };
}
with_doctrine_fields!(doctrine_override_impls);

impl From<Doctrine> for DoctrineOverrides {
    fn from(doctrine: Doctrine) -> Self {
        Self::from_doctrine(&doctrine)
    }
}

impl From<&Doctrine> for DoctrineOverrides {
    fn from(doctrine: &Doctrine) -> Self {
        Self::from_doctrine(doctrine)
    }
}
