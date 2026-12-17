//! Squad template wire types: catalog recipes the deployment screens (Skirmish, Map Maker) use to
//! place a whole squad, an officer's headquarters, a heavy MG team with its gun, or a full section
//! or Zug (its officer's group with the squads under it) in one action.
//!
//! Invariant: a template is placement data only. It describes who stands where at the start; the
//! placed soldiers, group and gun are ordinary scenario entries that Rust validates like any other.
//! Offsets are in a local frame: `x` metres forward along the squad's facing, `y` metres to its
//! right (y grows southward on the map, so "right" of an eastward facing is south).

use serde::{Deserialize, Serialize};

use super::{DoctrineOverrides, Formation, Point};

/// One soldier of a squad template.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadMember {
    pub definition_id: String,
    /// Local offset from the squad's anchor (forward, right), in metres.
    pub offset: Point,
    /// The squad's designated leader; exactly one member of a template leads.
    pub leader: bool,
}

/// The crew-served gun a heavy MG team template brings, emplaced and assigned to the team.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadGun {
    pub definition_id: String,
    /// Local offset from the squad's anchor (forward, right), in metres.
    pub offset: Point,
    /// Starting rounds, loaded and reserve together.
    pub ammo_rounds: u32,
}

/// A deployable squad: its soldiers, optional gun, and the doctrine its group starts with.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadTemplate {
    pub id: String,
    /// Display name, e.g. "French rifle squad (escouade)".
    pub name: String,
    /// Name given to each placed group, numbered per faction (e.g. "Escouade 2").
    pub group_name: String,
    pub description: String,
    pub members: Vec<SquadMember>,
    pub gun: Option<SquadGun>,
    pub doctrine: DoctrineOverrides,
    /// The nation the squad belongs to (that of its soldiers), for the palette filter.
    pub nation: Option<String>,
    /// Layouts for placing the squad in a drill formation, which the placed squad then keeps
    /// (its doctrine's `formation`). Empty for teams that do not drill in formation (HQs, MG
    /// teams); the `members` offsets are the open-order (`Loose`) layout.
    pub formations: Vec<SquadFormationLayout>,
    /// Squads placed with this one as its subordinate groups, in order (a section's escouades, a
    /// Zug's Gruppen); `members` are then its commander's group. Empty for a single squad.
    pub subsquads: Vec<SubSquad>,
}

/// One squad of a section or Zug template, placed as a subgroup of the commander's group. Its
/// offsets, open-order and per formation, are already in the parent template's frame.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SubSquad {
    /// The squad template it copies, e.g. "fr-escouade-1914".
    pub template_id: String,
    /// Name given to the placed group, numbered per faction (e.g. "Escouade 3").
    pub group_name: String,
    pub members: Vec<SquadMember>,
    pub doctrine: DoctrineOverrides,
    /// Layouts for the parent's drill formations, one offset per member in `members` order.
    pub formations: Vec<SquadFormationLayout>,
}

/// A squad template laid out in `formation`: one local offset per member, in `members` order,
/// at the simulation's own formation slots (default spacing), with the followers centred on the
/// anchor as in the open-order layout.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct SquadFormationLayout {
    pub formation: Formation,
    pub offsets: Vec<Point>,
}
