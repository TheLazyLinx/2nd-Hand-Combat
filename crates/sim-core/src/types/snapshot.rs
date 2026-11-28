use serde::{Deserialize, Serialize};

use super::{InventorySnapshot, Point, Surface, Sustainment};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Behavior {
    Searching,
    Investigating,
    Advancing,
    Engaging,
    FallingBack,
    Defending,
    Dead,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct TerrainStatus {
    pub surface: Surface,
    pub elevation: f64,
    pub movement_multiplier: f64,
    pub revealed: bool,
    pub protection: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Viewer {
    #[default]
    AllSeeing,
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Faction { faction_id: u32 },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Group { group_id: u32 },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ContactSource {
    Seen,
    Reported,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ContactSnapshot {
    pub enemy_id: u32,
    pub position: Point,
    pub source: ContactSource,
    pub observed_tick: u32,
    pub age_seconds: f64,
    pub hops: u32,
    pub error_radius: f64,
}

/// Deduplicated enemy contact known to a non-omniscient viewer (ADR 0011, Phase 12).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ViewerContact {
    pub enemy_id: u32,
    pub faction: u32,
    pub position: Point,
    pub source: ContactSource,
    pub currently_seen: bool,
    pub observed_tick: u32,
    pub age_seconds: f64,
    pub hops: u32,
    pub error_radius: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct UnitSnapshot {
    pub id: u32,
    pub faction: u32,
    pub position: Point,
    pub hp: f64,
    pub behavior: Behavior,
    pub target_id: Option<u32>,
    pub shots_fired: u32,
    pub terrain: TerrainStatus,
    pub inventory: InventorySnapshot,
    pub sustainment: Sustainment,
    pub mobility_factor: f64,
    #[serde(default)]
    pub contacts: Vec<ContactSnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
pub struct FactionResult {
    pub faction: u32,
    pub survivors: u32,
    pub casualties: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(rename_all = "snake_case")
)]
#[serde(rename_all = "snake_case")]
pub enum ResultReason {
    Elimination,
    SimultaneousElimination,
    Timeout,
    Stopped,
}

impl ResultReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elimination => "elimination",
            Self::SimultaneousElimination => "simultaneous_elimination",
            Self::Timeout => "timeout",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
pub struct BattleResult {
    pub winner: Option<u32>,
    pub reason: ResultReason,
    pub elapsed: f64,
    pub factions: Vec<FactionResult>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ImpactSource {
    Shot,
    Blast,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ImpactKind {
    Soldier,
    Obstacle,
    Ground,
    Vegetation,
    MaxRange,
    Blast,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ImpactEvent {
    pub tick: u32,
    pub shooter_id: u32,
    pub source: ImpactSource,
    // Shot origin in world coordinates; omitted (`None`) in non-omniscient views when the shooter is unseen.
    pub origin: Option<Point>,
    pub impact: Point,
    pub kind: ImpactKind,
    pub hit_unit_id: Option<u32>,
    pub friendly_fire: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub tick: u32,
    pub elapsed: f64,
    pub units: Vec<UnitSnapshot>,
    pub result: Option<BattleResult>,
    pub impacts: Vec<ImpactEvent>,
    #[serde(default)]
    pub viewer_contacts: Vec<ViewerContact>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct UnitInventoryUpdate {
    pub unit_id: u32,
    pub version: u32,
    pub inventory: InventorySnapshot,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct UnitContactsUpdate {
    pub unit_id: u32,
    pub contacts: Vec<ContactSnapshot>,
}
