//! Events an officer is told of: command handover, disobedience, orders nobody could take, Plan B/C
//! activations, squads breaking, rallying or giving up, and squads' step reports (ADR 0021 Part B,
//! ADR 0024, #318).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct HandoverEvent {
    pub tick: u32,
    pub previous_commander_id: u32,
    pub new_commander_id: u32,
    pub disruption_until_tick: u32,
}

/// What became of one of the player's squads' nerve (#318).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum SquadNerveKind {
    /// At least half its men still on the field are broken.
    Broke,
    /// It had broken, and fewer than half of them are broken now.
    Rallied,
    /// Every man it has left on the field has given himself up.
    Surrendered,
}

/// Word that one of the player's squads broke, rallied or surrendered, at `tick` (#318). Under
/// Commander POV it reaches him as any other report does, by voice or by runner.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadNerveEvent {
    pub tick: u32,
    pub group_id: u32,
    pub kind: SquadNerveKind,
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

/// Word that a dispatched order found nobody fit to take it (ADR 0021 §6). Every viewer sees it
/// only once the word has reached the commander, at `tick`. `group_id` is the squad it was sent to,
/// or `None` for an order called out nearby.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct UndeliveredOrder {
    pub tick: u32,
    pub seq: u32,
    pub group_id: Option<u32>,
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
