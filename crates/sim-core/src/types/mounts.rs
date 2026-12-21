//! Crew-served heavy machine gun & weapon proficiency wire types (ADR 0022).
//!
//! Invariant: pure serializable DTOs shared across Rust simulation, JSON snapshots, and
//! TypeScript (`ts-rs`); runtime mount logic lives in `crate::mounts`.

use serde::{Deserialize, Serialize};

use super::Point;

/// Per-soldier weapon training trait (ADR 0022 §4). Extensible across eras without locking
/// weapon operation to a rigid class.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum WeaponProficiency {
    HeavyMg,
    FieldArtillery,
}

/// Physical operating state of an emplaced crew-served weapon mount (ADR 0022 §2).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum MountStateKind {
    #[default]
    Emplaced,
    Pivoting,
    Packing,
    Packed,
    SettingUp,
}

/// Game-wide catalog definition of a crew-served emplaced weapon and its physical mount (ADR 0022 §1).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct EmplacedWeaponDefinition {
    pub id: String,
    pub name: String,
    pub mount_name: String,
    pub mass_kg: f64,
    pub ammo_item_id: String,
    pub feed_capacity: u32,
    pub range: f64,
    pub max_range: f64,
    pub burst_rounds: u32,
    pub cycle_seconds: f64,
    pub dispersion_moa: f64,
    pub muzzle_height: f64,
    pub traverse_half_arc_deg: f64,
    pub water_cooled: bool,
    pub setup_seconds: f64,
    pub pack_seconds: f64,
    pub pivot_seconds: f64,
    pub drag_speed_solo: f64,
    pub drag_speed_crew: f64,
    // The nation fielding the gun (palette filter); none for generic definitions.
    #[serde(default)]
    pub nation: Option<String>,
}

/// Portable scenario placement of one physical emplaced crew-served weapon (ADR 0022 §2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct EmplacedWeaponPlacement {
    pub id: u32,
    pub definition_id: String,
    pub position: Point,
    pub facing_rad: f64,
    #[serde(default)]
    pub initial_state: MountStateKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub initial_faction: Option<u32>,
    pub ammo_rounds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub assigned_group: Option<u32>,
    // Whether the crew has ranged the arc around `facing_rad` before the battle (ADR 0026 §4a);
    // absent, a gun placed `Emplaced` is ranged in and a packed one is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub ranged_in: Option<bool>,
}

/// Live or fog-filtered snapshot of one physical emplaced weapon mount (ADR 0022 §5).
/// Private internals (`loaded_rounds`, `reserve_rounds`, `heat`) are `None` for hostile
/// non-omniscient viewers; unspotted enemy mounts are omitted entirely.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct EmplacedWeaponSnapshot {
    pub destroyed: bool,
    pub id: u32,
    // The tick this describes: earlier than the frame's when the gun is shown as last reported.
    pub known_tick: u32,
    pub definition_id: String,
    pub position: Point,
    pub facing_rad: f64,
    pub traverse_half_arc_rad: f64,
    pub state: MountStateKind,
    pub faction: Option<u32>,
    pub assigned_group: Option<u32>,
    pub gunner_id: Option<u32>,
    pub loader_id: Option<u32>,
    pub crew_ids: Vec<u32>,
    pub loaded_rounds: Option<u32>,
    pub reserve_rounds: Option<u32>,
    pub heat: Option<f64>,
    pub jammed: bool,
    pub overheated: bool,
    pub clearing_jam: bool,
    pub reloading: bool,
    pub shots_fired: u32,
}
