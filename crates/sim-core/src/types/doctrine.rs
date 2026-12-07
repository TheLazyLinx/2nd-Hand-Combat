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

fn default_deployment_inertia() -> f64 {
    1.0
}

fn default_fire_while_rushing() -> bool {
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
}

impl Doctrine {
    /// Applies partial doctrine overrides onto this concrete doctrine in place.
    pub fn apply_overrides(&mut self, overrides: &DoctrineOverrides) {
        if let Some(v) = overrides.engagement_distance {
            self.engagement_distance = v;
        }
        if let Some(v) = overrides.fallback_hp {
            self.fallback_hp = v;
        }
        if let Some(v) = overrides.position_preference {
            self.position_preference = v;
        }
        if let Some(v) = overrides.route_preference {
            self.route_preference = v;
        }
        if let Some(ref v) = overrides.grenades {
            self.grenades = v.clone();
        }
        if let Some(ref v) = overrides.medical {
            self.medical = v.clone();
        }
        if let Some(v) = overrides.out_of_ammo_behavior {
            self.out_of_ammo_behavior = v;
        }
        if let Some(v) = overrides.fire_while_moving {
            self.fire_while_moving = v;
        }
        if let Some(v) = overrides.mission {
            self.mission = v;
        }
        if let Some(v) = overrides.charge_distance {
            self.charge_distance = v;
        }
        if let Some(v) = overrides.bayonet {
            self.bayonet = v;
        }
        if let Some(v) = overrides.max_shooters_per_target {
            self.max_shooters_per_target = v;
        }
        if let Some(v) = overrides.fire_at_suspected {
            self.fire_at_suspected = v;
        }
        if let Some(v) = overrides.formation {
            self.formation = v;
        }
        if let Some(v) = overrides.formation_spacing {
            self.formation_spacing = v;
        }
        if let Some(v) = overrides.formation_over_cover {
            self.formation_over_cover = v;
        }
        if let Some(v) = overrides.fire_discipline {
            self.fire_discipline = v;
        }
        if let Some(v) = overrides.initiative {
            self.initiative = v;
        }
        if let Some(v) = overrides.deployment_inertia {
            self.deployment_inertia = v;
        }
        if let Some(v) = overrides.fire_posture {
            self.fire_posture = v;
        }
        if let Some(v) = overrides.fire_while_rushing {
            self.fire_while_rushing = v;
        }
        if let Some(v) = overrides.fire_tempo {
            self.fire_tempo = v;
        }
        if let Some(v) = overrides.tempo_latitude {
            self.tempo_latitude = v;
        }
    }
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
}

impl DoctrineOverrides {
    pub fn from_doctrine(doctrine: &Doctrine) -> Self {
        Self {
            engagement_distance: Some(doctrine.engagement_distance),
            fallback_hp: Some(doctrine.fallback_hp),
            position_preference: Some(doctrine.position_preference),
            route_preference: Some(doctrine.route_preference),
            grenades: Some(doctrine.grenades.clone()),
            medical: Some(doctrine.medical.clone()),
            out_of_ammo_behavior: Some(doctrine.out_of_ammo_behavior),
            fire_while_moving: Some(doctrine.fire_while_moving),
            mission: Some(doctrine.mission),
            charge_distance: Some(doctrine.charge_distance),
            bayonet: Some(doctrine.bayonet),
            max_shooters_per_target: Some(doctrine.max_shooters_per_target),
            fire_at_suspected: Some(doctrine.fire_at_suspected),
            formation: Some(doctrine.formation),
            formation_spacing: Some(doctrine.formation_spacing),
            formation_over_cover: Some(doctrine.formation_over_cover),
            fire_discipline: Some(doctrine.fire_discipline),
            initiative: Some(doctrine.initiative),
            deployment_inertia: Some(doctrine.deployment_inertia),
            fire_posture: Some(doctrine.fire_posture),
            fire_while_rushing: Some(doctrine.fire_while_rushing),
            fire_tempo: Some(doctrine.fire_tempo),
            tempo_latitude: Some(doctrine.tempo_latitude),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.engagement_distance.is_none()
            && self.fallback_hp.is_none()
            && self.position_preference.is_none()
            && self.route_preference.is_none()
            && self.grenades.is_none()
            && self.medical.is_none()
            && self.out_of_ammo_behavior.is_none()
            && self.fire_while_moving.is_none()
            && self.mission.is_none()
            && self.charge_distance.is_none()
            && self.bayonet.is_none()
            && self.max_shooters_per_target.is_none()
            && self.fire_at_suspected.is_none()
            && self.formation.is_none()
            && self.formation_spacing.is_none()
            && self.formation_over_cover.is_none()
            && self.fire_discipline.is_none()
            && self.initiative.is_none()
            && self.deployment_inertia.is_none()
            && self.fire_posture.is_none()
            && self.fire_while_rushing.is_none()
            && self.fire_tempo.is_none()
            && self.tempo_latitude.is_none()
    }
}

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
