//! Doctrine options on the wire: grenade and medical doctrine, out-of-ammo behaviour, mission,
//! bayonet, charge trigger, formation, fire discipline and posture, initiative, position and route preferences,
//! doctrine presets, and the numeric `DoctrineRules` editors validate against.

use super::DoctrineOverrides;
use serde::{Deserialize, Serialize};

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
    /// Once he has been out of contact for `safe_seconds`.
    OutOfContact,
    /// At once, even in contact.
    LowHealth,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct MedicalDoctrine {
    // When he dresses his own wounds. Only a bleeding man does.
    pub policy: MedicalPolicy,
    pub safe_seconds: f64,
    pub cooldown_seconds: f64,
    // Whether he dresses a fallen comrade's wounds, whatever `policy` says of his own; off for a
    // man who should not leave his work, such as a gunner.
    #[serde(default = "default_aid_comrades")]
    pub aid_comrades: bool,
}

fn default_aid_comrades() -> bool {
    true
}

impl Default for MedicalDoctrine {
    fn default() -> Self {
        Self {
            policy: MedicalPolicy::OutOfContact,
            safe_seconds: 5.0,
            cooldown_seconds: 10.0,
            aid_comrades: true,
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

/// What, besides `charge_distance`, a soldier waits for before he charges (ADR 0032 §1).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ChargeTrigger {
    /// Charges as soon as the nearest known enemy is inside `charge_distance`.
    #[default]
    Distance,
    /// Also waits until fire superiority shows: the fire on him has slackened and the enemy he
    /// would charge, if he can see him, is down (1906 *Exerzier-Reglement*).
    EnemySuppressed,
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

/// How long a soldier aims each shot (ADR 0026 §3). Applies to soldiers with an aiming skill (the
/// 1914 catalog); others fire on their weapon cycle alone.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum FireTempo {
    /// A fixed short aim (about 0.3 s).
    Rapid,
    /// Aims until his spread is about half the target's height, at most 4 s.
    #[default]
    Aimed,
    /// Aims to near his best (about three aiming time constants).
    Deliberate,
}

/// How far a soldier may depart from `FireTempo` on his own (ADR 0026 §3).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum TempoLatitude {
    /// Never departs.
    Strict,
    /// One step: faster within 50 m or against a charging enemy, slower beyond 300 m.
    #[default]
    Limited,
    /// Picks the tempo from range and target size.
    Free,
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
    /// Older scenarios may say `balanced`, a near copy of this that was removed.
    #[serde(alias = "balanced")]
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
    // Below `min` a man is down before he can fall back, so an editor offers `0` (never) instead.
    pub fallback_hp: Rule,
    pub grenade_max_distance: Rule,
    pub grenade_min_enemies: Rule,
    pub grenade_safety_margin: Rule,
    pub medical_safe_seconds: Rule,
    pub medical_cooldown_seconds: Rule,
    pub charge_distance: Rule,
    pub max_shooters_per_target: Rule,
    pub formation_spacing: Rule,
    pub deployment_inertia: Rule,
}
