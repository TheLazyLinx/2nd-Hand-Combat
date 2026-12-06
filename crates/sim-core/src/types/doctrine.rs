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

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum GrenadePolicy {
    Never,
    Clusters,
    AnySafeTarget,
    EmptyRifleOnly,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct GrenadeDoctrine {
    pub policy: GrenadePolicy,
    pub max_distance: f64,
    pub min_enemies: u32,
    pub safety_margin: f64,
}
impl Default for GrenadeDoctrine {
    fn default() -> Self {
        Self {
            policy: GrenadePolicy::Clusters,
            max_distance: 6.0,
            min_enemies: 2,
            safety_margin: 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum MedicalPolicy {
    Never,
    OutOfContact,
    LowHealth,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct MedicalDoctrine {
    pub policy: MedicalPolicy,
    pub hp_threshold: f64,
    pub safe_seconds: f64,
    pub cooldown_seconds: f64,
}
impl Default for MedicalDoctrine {
    fn default() -> Self {
        Self {
            policy: MedicalPolicy::OutOfContact,
            hp_threshold: 50.0,
            safe_seconds: 5.0,
            cooldown_seconds: 10.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum OutOfAmmoBehavior {
    #[default]
    Withdraw,
    ContinueDoctrine,
}

/// Unit mission (ADR 0014 §9): `patrol` keeps pre-v5 behaviour; `hold` stays within the unit's
/// reposition radius of its placement.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Mission {
    #[default]
    Patrol,
    Hold,
}

/// When a soldier fixes its bayonet (ADR 0015).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum BayonetPolicy {
    Never,
    #[default]
    OnCharge,
    Fixed,
}

/// Squad formation posture (ADR 0018).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Formation {
    #[default]
    Loose,
    Line,
    SkirmishLine,
    Column,
}

/// Squad fire discipline (ADR 0018).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum FireDiscipline {
    #[default]
    AtWill,
    Volley,
    /// Concealed: no aimed, beaten-zone, or grenade fire (heavy MGs included) until an observed
    /// enemy has fired on the soldier (or on a gun's crew) within `fire_target_memory_seconds` or
    /// closes within `aim::hold_fire::HOLD_FIRE_CLOSE_RANGE_M`.
    HoldFire,
}

/// Posture a soldier takes when stopped to fight (ADR 0025). Pinned soldiers go prone and moving
/// soldiers stand whatever the setting.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum FirePosture {
    /// The lowest posture (prone, kneeling, standing) that still sees and can shoot the primary
    /// known threat, and standing when no threat is known or one is inside charge distance.
    #[default]
    Auto,
    Standing,
    Kneeling,
    Prone,
}

/// Squad tactical initiative (ADR 0018).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Initiative {
    #[default]
    High,
    Low,
}

/// Curated data-driven doctrine preset exposed by `Catalog` (ADR 0018 §7).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct DoctrinePreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub doctrine: DoctrineOverrides,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum PositionPreference {
    Balanced,
    Cover,
    Concealment,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum RoutePreference {
    Fastest,
    Protected,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
pub struct Rule {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct DoctrineRules {
    // Metres. Decisions also cap it at the equipped weapon's range (validation warns above it).
    pub engagement_distance: Rule,
    pub grenade_max_distance: Rule,
    pub grenade_min_enemies: Rule,
    pub grenade_safety_margin: Rule,
    pub medical_hp_threshold: Rule,
    pub medical_safe_seconds: Rule,
    pub medical_cooldown_seconds: Rule,
    pub charge_distance: Rule,
    pub max_shooters_per_target: Rule,
    pub formation_spacing: Rule,
    pub deployment_inertia: Rule,
}

#[cfg(test)]
mod doctrine_serde_tests {
    use super::*;
    #[test]
    fn absent_new_fields_receive_defaults_but_partial_groups_are_rejected() {
        let legacy = r#"{"engagementDistance":8,"fallbackHp":30,"positionPreference":"balanced","routePreference":"fastest"}"#;
        let d: Doctrine = serde_json::from_str(legacy).unwrap();
        assert_eq!(d.grenades.policy, GrenadePolicy::Clusters);
        assert_eq!(d.medical.policy, MedicalPolicy::OutOfContact);
        assert_eq!(d.out_of_ammo_behavior, OutOfAmmoBehavior::Withdraw);
        assert!(!d.fire_while_moving);
        assert_eq!(d.mission, Mission::Patrol);
        assert_eq!(d.charge_distance, 0.0);
        assert_eq!(d.bayonet, BayonetPolicy::OnCharge);
        assert_eq!(d.max_shooters_per_target, 0);
        assert!(!d.fire_at_suspected);
        assert_eq!(d.formation, Formation::Loose);
        assert_eq!(d.formation_spacing, 0.0);
        assert!(!d.formation_over_cover);
        assert_eq!(d.fire_discipline, FireDiscipline::AtWill);
        assert_eq!(d.initiative, Initiative::High);
        assert_eq!(d.deployment_inertia, 1.0);
        let partial = r#"{"engagementDistance":8,"fallbackHp":30,"positionPreference":"balanced","routePreference":"fastest","medical":{"policy":"never"}}"#;
        assert!(serde_json::from_str::<Doctrine>(partial).is_err());
    }
}
