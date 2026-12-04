//! Officer Mode v1 wire types: mode config, typed live orders, tick-stamped order log,
//! delivery transport enum, 2IC handover events, and live officer snapshots (ADR 0021 Part B).

use serde::{Deserialize, Serialize};

use super::{FireDiscipline, Formation, Point, RoutePreference};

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
    CancelOrder,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OrderInput {
    pub target: OrderTarget,
    pub payload: OrderPayload,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct CommandOrder {
    pub seq: u32,
    pub issued_tick: u32,
    pub issuer_unit_id: u32,
    pub target: OrderTarget,
    pub payload: OrderPayload,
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OfficerSnapshot {
    pub player_faction: u32,
    pub active_commander_id: Option<u32>,
    pub allow_all_seeing_viewer: bool,
    pub effective_voice_range: f64,
    pub effective_whistle_range: f64,
    pub handover_until_tick: u32,
    pub last_handover: Option<HandoverEvent>,
    pub commander_move: Option<Point>,
    pub follow_group_id: Option<u32>,
    pub follow_distance_m: Option<f64>,
    pub in_transit_orders: Vec<InTransitOrderSnapshot>,
    pub active_group_orders: Vec<ActiveGroupOrderSnapshot>,
}
