//! Wire types for a scenario and its checks: factions, groups, unit placements, objective zones,
//! presets, validation and analysis results, and the startup `Catalog`; plus `is_hostile`, the
//! one friend-or-foe test.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::{
    ArenaMap, Doctrine, DoctrineOverrides, DoctrinePreset, DoctrineRules, EditorRules,
    EmplacedWeaponDefinition, EmplacedWeaponPlacement, InventorySnapshot, ItemDefinition,
    ItemUseProperties, MapPreset, NamedLoadout, NonBattleCondition, OfficerExperience,
    OfficerModeConfig, OrderPlan, Point, ResolvedGroupDoctrine, ResolvedUnitDoctrine,
    SquadTemplate, SurfaceDefinition, TerrainCellInfo, UnitDefinition, UnitLoadout,
    WeaponDefinition, WeaponProficiency,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum PatrolDirection {
    #[default]
    Forward,
    Reverse,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct FactionDefinition {
    pub id: u32,
    pub name: String,
    pub color: u32,
    #[serde(default)]
    pub patrol_direction: PatrolDirection,
    #[serde(default)]
    pub doctrine: DoctrineOverrides,
}

/// Recursive command/organization group node (ADR 0010).
/// The same structure represents fireteam, section, platoon, company, and higher echelons.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct GroupDefinition {
    pub id: u32,
    pub name: String,
    pub faction: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub parent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub leader: Option<u32>,
    #[serde(default)]
    pub doctrine: DoctrineOverrides,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub standing_plan: Option<OrderPlan>,
}

/// The single hostility predicate between two faction IDs, called by every system that tells
/// friend from foe. Currently all distinct factions are mutually hostile. A future diplomacy or
/// relations table changes this function (and gains the data it needs) in one place.
#[inline]
pub fn is_hostile(faction_a: u32, faction_b: u32) -> bool {
    faction_a != faction_b
}

/// True when some pair of `factions` is mutually hostile (`is_hostile`).
pub(crate) fn any_hostile_pair(factions: &[u32]) -> bool {
    factions
        .iter()
        .enumerate()
        .any(|(i, &a)| factions[i + 1..].iter().any(|&b| is_hostile(a, b)))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct UnitPlacement {
    pub id: u32,
    pub faction: u32,
    pub definition_id: String,
    pub position: Point,
    #[serde(default)]
    pub doctrine: DoctrineOverrides,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub group: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub loadout: Option<UnitLoadout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub starting_condition: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub non_battle_condition: Option<NonBattleCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub proficiencies: Option<Vec<WeaponProficiency>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub officer_experience: Option<OfficerExperience>,
}

// A built-in complete scenario: map, factions, groups, loadouts, soldiers, and doctrine.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ScenarioPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub scenario: Scenario,
}

/// Geometric shape for a territorial objective zone (ADR 0020 §1).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ObjectiveZoneShape {
    Circle {
        center: Point,
        radius: f64,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
}

impl ObjectiveZoneShape {
    /// True when `p` lies inside or on the boundary of this objective zone.
    #[inline]
    pub fn contains(&self, p: Point) -> bool {
        match *self {
            Self::Circle { center, radius } => p.distance(center) <= radius + 1e-9,
            Self::Rect {
                x,
                y,
                width,
                height,
            } => {
                p.x >= x - 1e-9
                    && p.x <= x + width + 1e-9
                    && p.y >= y - 1e-9
                    && p.y <= y + height + 1e-9
            }
        }
    }

    /// Geometric centre of the objective zone in world coordinates.
    #[inline]
    pub fn center(&self) -> Point {
        match *self {
            Self::Circle { center, .. } => center,
            Self::Rect {
                x,
                y,
                width,
                height,
            } => Point {
                x: x + width * 0.5,
                y: y + height * 0.5,
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveZoneDefinition {
    pub id: u32,
    pub name: String,
    pub shape: ObjectiveZoneShape,
    // Uncontested occupancy duration (seconds) required to capture the zone.
    pub hold_seconds: f64,
    // Optional faction ID owning the zone at tick 0 (`None` = neutral).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub initial_owner: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    pub map: ArenaMap,
    pub seed: u32,
    pub factions: Vec<FactionDefinition>,
    #[serde(default)]
    pub groups: Vec<GroupDefinition>,
    pub units: Vec<UnitPlacement>,
    #[serde(default)]
    pub loadouts: Vec<NamedLoadout>,
    #[serde(default)]
    pub objective_zones: Vec<ObjectiveZoneDefinition>,
    #[serde(default)]
    pub emplaced_weapons: Vec<EmplacedWeaponPlacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub officer_mode: Option<OfficerModeConfig>,
    pub time_limit: Option<f64>,
}

impl Scenario {
    pub fn faction(&self, id: u32) -> Option<&FactionDefinition> {
        self.factions.iter().find(|f| f.id == id)
    }

    pub fn group(&self, id: u32) -> Option<&GroupDefinition> {
        self.groups.iter().find(|g| g.id == id)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum IssueCode {
    InvalidMapDimensions,
    InvalidTerrainArrays,
    ExcessiveScenarioElements,
    ExcessiveLoadoutEntries,
    InvalidObstacle,
    ExcessiveObstacleFootprint,
    NonFiniteValue,
    GroupCycle,
    GroupDepthExceeded,
    TooFewFactions,
    DuplicateFactionId,
    InvalidFactionName,
    InvalidFactionColor,
    InvalidTimeLimit,
    InvalidLoadoutName,
    DuplicateLoadoutName,
    InvalidLoadout,
    DuplicateGroupId,
    InvalidGroupName,
    UnknownGroupFaction,
    UnknownGroupParent,
    GroupParentFactionMismatch,
    InvalidGroupLeader,
    UnknownUnitGroup,
    UnitGroupFactionMismatch,
    EmptyGroup,
    GroupWithoutLeader,
    OverlappingObstacle,
    BlockedPatrolPoint,
    DuplicateUnitId,
    UnknownUnitFaction,
    UnknownUnitDefinition,
    BlockedUnitPlacement,
    OverlappingUnitPlacement,
    InvalidDoctrine,
    InvalidInventoryDoctrine,
    UnknownUnitLoadout,
    FactionUnitLimitExceeded,
    EmptyFaction,
    NoPatrolPoints,
    SteepTransitions,
    DisconnectedRegions,
    EngagementDistanceExceedsWeaponRange,
    DuplicateObjectiveId,
    InvalidObjectiveZone,
    UnknownObjectiveFaction,
    BlockedObjectiveZone,
    InvalidOfficerMode,
    DuplicateEmplacedWeaponId,
    UnknownEmplacedWeaponDefinition,
    BlockedEmplacedWeapon,
    UnknownEmplacedWeaponFaction,
    UnknownEmplacedWeaponGroup,
    InvalidEmplacedWeapon,
    InvalidStandingPlan,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub code: IssueCode,
    pub message: String,
    pub unit_id: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
pub struct Validation {
    pub valid: bool,
    pub issues: Vec<ValidationIssue>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct AnalysisIssue {
    pub code: IssueCode,
    pub severity: IssueSeverity,
    pub message: String,
    pub unit_id: Option<u32>,
    pub position: Option<Point>,
}

/// Resolved starting inventory and held weapon range for one unit placement, computed by Rust
/// during scenario analysis so the browser UI never duplicates loadout or capacity rules.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ResolvedUnitInventory {
    pub unit_id: u32,
    pub inventory: Option<InventorySnapshot>,
    pub held_weapon_range: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ScenarioAnalysis {
    pub structural_valid: bool,
    pub can_start: bool,
    pub issues: Vec<AnalysisIssue>,
    pub cells: Vec<TerrainCellInfo>,
    pub steep_edges: Vec<Point>,
    pub unit_doctrines: Vec<ResolvedUnitDoctrine>,
    pub group_doctrines: Vec<ResolvedGroupDoctrine>,
    pub unit_inventories: Vec<ResolvedUnitInventory>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub editor_rules: EditorRules,
    pub maps: Vec<MapPreset>,
    // Built-in complete scenarios.
    pub scenarios: Vec<ScenarioPreset>,
    // Built-in pairs of linked battles.
    pub operations: Vec<crate::OperationPreset>,
    pub surfaces: Vec<SurfaceDefinition>,
    pub low_obstacle_height: f64,
    pub full_obstacle_height: f64,
    pub units: Vec<UnitDefinition>,
    pub weapons: Vec<WeaponDefinition>,
    pub emplaced_weapons: Vec<EmplacedWeaponDefinition>,
    // Metres within which a gun's assigned squad sends soldiers to crew it, and within which any
    // friendly soldier takes up a gun without a crew (deployment screens show both).
    pub gun_crew_radius: f64,
    pub gun_pickup_radius: f64,
    // Whole-squad deployment recipes for Skirmish and Map Maker.
    pub squad_templates: Vec<SquadTemplate>,
    pub default_factions: Vec<FactionDefinition>,
    pub default_doctrine: Doctrine,
    pub doctrine_presets: Vec<DoctrinePreset>,
    pub items: Vec<ItemDefinition>,
    pub item_use_properties: BTreeMap<String, ItemUseProperties>,
    pub default_inventory: InventorySnapshot,
    pub doctrine_rules: DoctrineRules,
    pub max_per_faction: u32,
    pub default_time_limit: f64,
    pub default_seed: u32,
}
