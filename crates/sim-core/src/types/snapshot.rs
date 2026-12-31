//! Wire snapshot types sent from the simulation Worker to the UI each publish: unit, contact,
//! group, objective, and battle snapshots plus incremental inventory and contact updates.
//! Battle results and impact events live in `outcome.rs`.
//!
//! Invariant: these are presentation data only; the UI never feeds them back into simulation.

use serde::{Deserialize, Serialize};

use super::{
    BattleResult, EmplacedWeaponSnapshot, Formation, ImpactEvent, InventorySnapshot,
    OfficerSnapshot, Point, Surface, Sustainment,
};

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
    // Suppressed to ground (ADR 0014): prone, not advancing.
    Pinned,
    // Broken and running for its faction's retreat edge (ADR 0014).
    Routing,
    // Out of the fight as a prisoner, unless his own side frees him (ADR 0014).
    Surrendered,
    // Left the battlefield at its retreat edge (ADR 0014).
    Fled,
    // Running at the enemy with intent to close (ADR 0015).
    Charging,
    // In close-combat contact (ADR 0015).
    Melee,
    // Downed / WIA: combat-ineffective, bleeding slowly until stabilized (ADR 0023).
    Incapacitated,
}

/// Discrete combat injury layer (ADR 0023 §3).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum InjuryState {
    #[default]
    Healthy,
    LightlyWounded,
    Incapacitated,
    Killed,
}

/// Lightweight body hit zone for physical posture & future armor hooks (ADR 0023 §3).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum HitZone {
    Head,
    Torso,
    Limb,
}

/// Optional non-battle attrition / fitness condition hook (ADR 0023 §2).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum NonBattleCondition {
    Dysentery,
    Exhausted,
    ChronicStress,
}

/// Live two-layer wound & combat fitness readout for one unit (ADR 0023 §4).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct WoundSnapshot {
    pub condition: f64,
    pub injury: InjuryState,
    pub bleeding: bool,
    pub stabilized: bool,
    pub last_hit_zone: Option<HitZone>,
    pub non_battle_condition: Option<NonBattleCondition>,
}

/// Work that keeps a soldier from his rifle (ADR 0031 §2, §5).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum FieldworkTask {
    DressingOwnWound,
    DressingComrade,
    Digging,
    // Lying in a finished rifle-pit scrape.
    InScrape,
}

/// The inspected soldier's field dressing or rifle-pit work (ADR 0031).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct FieldworkSnapshot {
    pub task: FieldworkTask,
    // Share done, `0–1`; `1` in a finished scrape.
    pub progress: f64,
    // Seconds left of a field dressing; `None` for digging, whose pace is shared by the cell.
    pub remaining_seconds: Option<f64>,
}

/// Morale level of a morale-enabled unit, highest precedence first:
/// `surrendered > broken > pinned > shaken > wary > steady` (ADR 0014).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum MoraleStateKind {
    Steady,
    Shaken,
    Pinned,
    Broken,
    Surrendered,
    /// Between Steady and Shaken: calm again, in a section whose losses keep him from Steady.
    Wary,
}

/// Physical posture (ADR 0014 §8; kneeling, ADR 0025).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Stance {
    #[default]
    Standing,
    Prone,
    Kneeling,
}

/// Live morale readout for one morale-enabled unit (ADR 0014 §11).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct MoraleSnapshot {
    pub state: MoraleStateKind,
    pub morale: f64,
    pub suppression: f64,
    pub exertion: f64,
    pub stance: Stance,
}

/// Live weapon, magazine, reload, bayonet, and blade readout (ADR 0017 §7).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct WeaponStatusSnapshot {
    pub ready_item_id: Option<String>,
    pub blade_drawn: bool,
    pub magazine_loaded: Option<u32>,
    pub magazine_capacity: Option<u32>,
    pub reloading: bool,
    pub fixed_bayonet: Option<String>,
    pub switching: bool,
    #[serde(default)]
    pub sheathing: bool,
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
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Commander { unit_id: u32 },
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

/// Deduplicated enemy contact known to a non-omniscient viewer (ADR 0011).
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
    // `None` for a visible enemy when the player turned "Exact enemy health" off.
    pub hp: Option<f64>,
    pub behavior: Behavior,
    pub target_id: Option<u32>,
    pub shots_fired: u32,
    pub terrain: TerrainStatus,
    // Inventory, sustainment, and mobility are `None` when the unit is hostile to a
    // non-omniscient viewer: fog of war withholds an enemy's kit and needs.
    pub inventory: Option<InventorySnapshot>,
    pub sustainment: Option<Sustainment>,
    pub mobility_factor: Option<f64>,
    #[serde(default)]
    pub contacts: Vec<ContactSnapshot>,
    // `None` for units without a morale model (legacy infantry) or private hostile state.
    #[serde(default)]
    pub morale: Option<MoraleSnapshot>,
    // `None` for unarmed units or private hostile state in non-omniscient views.
    #[serde(default)]
    pub weapon: Option<WeaponStatusSnapshot>,
    // `None` for units without the two-layer wound model or private hostile state (ADR 0023).
    #[serde(default)]
    pub vitals: Option<WoundSnapshot>,
    // Field dressing or rifle-pit work; `None` when idle or private hostile state (ADR 0031).
    #[serde(default)]
    pub fieldwork: Option<FieldworkSnapshot>,
}

/// Group-level presentation cue for formations, reorganization inertia, and active volleys (ADR 0018 §8).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct GroupSnapshot {
    pub group_id: u32,
    pub formation: Formation,
    pub heading_rad: f64,
    pub leader_id: Option<u32>,
    /// Every man who has led the group this battle, in turn, the one it followed in first. Each
    /// frame fills it in; the leader now is `leader_id`.
    #[serde(default)]
    pub led_by: Vec<u32>,
    pub reorganizing: bool,
    pub volley_active: bool,
}

/// Live or fog-filtered status of one territorial objective zone (ADR 0020 §5).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveZoneSnapshot {
    pub id: u32,
    pub owner: Option<u32>,
    pub capturing_faction: Option<u32>,
    pub progress: f64,
    pub contested: bool,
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
    #[serde(default)]
    pub groups: Vec<GroupSnapshot>,
    #[serde(default)]
    pub objectives: Vec<ObjectiveZoneSnapshot>,
    #[serde(default)]
    pub emplaced_weapons: Vec<EmplacedWeaponSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub officer: Option<OfficerSnapshot>,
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
    // Terrain under the inspected unit. Protection is `None` unless the unit is the viewer's own
    // and has a target (computed only for the inspected unit, not every unit every frame).
    pub terrain: TerrainStatus,
    // `None` for a visible enemy, whose supply fog of war withholds (ADR 0011 §4).
    pub sustainment: Option<Sustainment>,
    pub mobility_factor: Option<f64>,
    // Inspected unit's live morale readout for compact-snapshot mode (ADR 0014 §11).
    #[serde(default)]
    pub morale: Option<MoraleSnapshot>,
    // Inspected unit's live weapon/magazine/blade readout for compact-snapshot mode.
    #[serde(default)]
    pub weapon: Option<WeaponStatusSnapshot>,
    // Inspected unit's live two-layer wound/fitness readout for compact-snapshot mode (ADR 0023).
    #[serde(default)]
    pub vitals: Option<WoundSnapshot>,
    // Inspected unit's field dressing or rifle-pit work (ADR 0031).
    #[serde(default)]
    pub fieldwork: Option<FieldworkSnapshot>,
}
