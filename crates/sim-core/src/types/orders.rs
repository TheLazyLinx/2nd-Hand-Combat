//! Officer Mode v1/v2 wire types: mode config, officer experience tiers, typed live orders,
//! stacked order queues, Plan B/C contingencies, compliance/contingency events, tick-stamped
//! order log, delivery transport enum, 2IC handover events, and live officer snapshots
//! (ADR 0021 Part B, ADR 0024).

use serde::{Deserialize, Serialize};

use super::{FireDiscipline, Formation, Point, RoutePreference};

/// Officer command-experience tier scaling direct span, queue depth, contingency branches,
/// and dispatch friction (ADR 0024 §1).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum OfficerExperience {
    Green,
    #[default]
    Regular,
    Veteran,
    Master,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OfficerModeConfig {
    // Faction commanded by the player.
    pub player_faction: u32,
    // Optional explicit starting commander unit ID; `None` picks the root group acting leader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub commander_unit_id: Option<u32>,
    // Explicit setup opt-in (default `false`); locks viewer to Commander POV when `false`.
    #[serde(default)]
    pub allow_all_seeing_viewer: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OrderTarget {
    CommanderSelf,
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Group {
        group_id: u32,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    NearbyVoice {
        radius_m: f64,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OrderPayload {
    RequestFire {
        center: Point,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    CommanderMove {
        destination: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts-export", ts(optional))]
        route: Option<RoutePreference>,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    CommanderFollow {
        group_id: u32,
        distance_m: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    MoveAdvance {
        destination: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts-export", ts(optional))]
        route: Option<RoutePreference>,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    Hold {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts-export", ts(optional))]
        position: Option<Point>,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    AssaultCharge {
        target_point: Point,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    FallBackRally {
        destination: Point,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    FireOnBeatenZone {
        center: Point,
        radius: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    SetFormation {
        formation: Formation,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    SetFireDiscipline {
        discipline: FireDiscipline,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    OrientEmplaced {
        mount_id: u32,
        target_point: Point,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    RelocateEmplaced {
        mount_id: u32,
        destination: Point,
        facing_rad: f64,
    },
    CancelOrder,
}

/// Condition that advances a multi-step squad order queue to its next `OrderStep` (ADR 0024 §2).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum StepCompletion {
    #[default]
    Immediate,
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    OnArrival {
        radius_m: f64,
    },
    OnFormationReady,
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    AfterSeconds {
        seconds: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    OnObjectiveCaptured {
        objective_id: u32,
    },
    /// Word has reached this squad that friendly group `group_id` completed main-plan step
    /// `step_index` (0-based) of the plan it is following. The report travels with the
    /// commander-report delay (voice or runner), never at once (ADR 0024 §2a).
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    OnGroupStepCompleted {
        group_id: u32,
        step_index: u32,
    },
}

/// One sequential step inside an `OrderPlan` or `ContingencyBranch` (ADR 0024 §2).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OrderStep {
    pub payload: OrderPayload,
    pub advance_when: StepCompletion,
}

/// Strictly local/perceived squad trigger for a Plan B or Plan C branch (ADR 0024 §3).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ContingencyTrigger {
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    PinnedForSeconds {
        seconds: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    CasualtiesExceedPercent {
        percent: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    ObjectiveCaptured {
        objective_id: u32,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    OfficerContactLostSeconds {
        seconds: f64,
    },
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    AmmoBelowPercent {
        percent: f64,
    },
    HeavyMgJammedOrLost,
    /// As `StepCompletion::OnGroupStepCompleted`: fires once word arrives that friendly group
    /// `group_id` completed main-plan step `step_index` (ADR 0024 §2a).
    #[serde(rename_all = "camelCase")]
    #[cfg_attr(feature = "ts-export", ts(rename_all = "camelCase"))]
    GroupStepCompleted {
        group_id: u32,
        step_index: u32,
    },
}

/// One fallback branch (Plan B / Plan C) evaluated in order and activated once (ADR 0024 §3).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ContingencyBranch {
    pub label: String,
    pub trigger: ContingencyTrigger,
    pub steps: Vec<OrderStep>,
}

/// Stacked multi-step squad plan with optional Plan B / Plan C contingency branches (ADR 0024 §2–§3).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OrderPlan {
    pub steps: Vec<OrderStep>,
    #[serde(default)]
    pub contingencies: Vec<ContingencyBranch>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OrderInput {
    pub target: OrderTarget,
    pub payload: OrderPayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub plan: Option<OrderPlan>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct CommandOrder {
    pub seq: u32,
    pub issued_tick: u32,
    pub issuer_unit_id: u32,
    pub target: OrderTarget,
    pub payload: OrderPayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub plan: Option<OrderPlan>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum OrderTransport {
    SelfDirect,
    Voice,
    Whistle,
    Messenger,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct InTransitOrderSnapshot {
    pub seq: u32,
    pub target: OrderTarget,
    pub payload: OrderPayload,
    pub issued_tick: u32,
    pub deliver_tick: u32,
    pub transport: OrderTransport,
    pub origin: Point,
    pub destination: Point,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ActiveGroupOrderSnapshot {
    pub group_id: u32,
    pub maneuver: Option<OrderPayload>,
    pub beaten_zone: Option<Point>,
    pub beaten_zone_radius: Option<f64>,
    pub delivered_tick: u32,
    pub active_step_index: u32,
    pub total_steps: u32,
    pub active_branch: Option<String>,
    pub remaining_steps: Vec<OrderStep>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct HandoverEvent {
    pub tick: u32,
    pub previous_commander_id: u32,
    pub new_commander_id: u32,
    pub disruption_until_tick: u32,
}

/// Active soldier disobedience category emitted by the compliance gate (ADR 0024 §4).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum ComplianceEventKind {
    RefusedDangerCloseFire,
    /// A stressed soldier fired on an ordered zone despite a known friendly (blue-on-blue risk).
    FiredDespiteFriendlies,
    BalkedCharge,
    /// A `Pinned` soldier in cover refused an ordered advance.
    RefusedAdvance,
    UnauthorizedFallback,
    BrokeFireDiscipline,
}

/// Deduplicated active disobedience notice surfaced on `OfficerSnapshot` (ADR 0024 §4).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ComplianceEvent {
    pub tick: u32,
    pub group_id: Option<u32>,
    pub unit_id: u32,
    pub kind: ComplianceEventKind,
}

/// One-shot Plan B / Plan C contingency activation notice (ADR 0024 §3).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ContingencyEvent {
    pub tick: u32,
    pub group_id: u32,
    pub label: String,
}

/// A squad's report that it completed a main-plan step, sent to one squad waiting on it
/// (ADR 0024 §2a). Native only for now: `Battle::recent_step_reports` (tests, `report1914`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepReport {
    /// Tick the reporting group completed the step.
    pub completed_tick: u32,
    pub from_group_id: u32,
    pub step_index: u32,
    pub to_group_id: u32,
    /// Tick the word reaches the waiting group's acting leader.
    pub deliver_tick: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OfficerSnapshot {
    pub player_faction: u32,
    pub active_commander_id: Option<u32>,
    pub allow_all_seeing_viewer: bool,
    pub commander_experience: OfficerExperience,
    pub direct_span: u32,
    pub active_direct_groups: u32,
    pub max_queue_steps: u32,
    pub max_contingencies: u32,
    pub effective_voice_range: f64,
    pub effective_whistle_range: f64,
    pub handover_until_tick: u32,
    pub last_handover: Option<HandoverEvent>,
    pub commander_move: Option<Point>,
    pub follow_group_id: Option<u32>,
    pub follow_distance_m: Option<f64>,
    pub in_transit_orders: Vec<InTransitOrderSnapshot>,
    pub active_group_orders: Vec<ActiveGroupOrderSnapshot>,
    pub recent_contingencies: Vec<ContingencyEvent>,
    pub recent_compliance: Vec<ComplianceEvent>,
}
