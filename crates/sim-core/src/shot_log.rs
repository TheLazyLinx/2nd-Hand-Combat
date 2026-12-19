//! Opt-in, omniscient per-round shot log for offline analysis (`sim-bench`), BAL-1 step 1.
//!
//! Each landed round, rifle or heavy MG, appends one `ShotRecord` saying what the firer meant
//! to hit as well as what the round struck, so a hit on another man can be told from an
//! intended one.
//!
//! Invariants:
//! - Recording reads only state the fire path already computed; it draws no randomness and
//!   writes nothing the simulation reads, so a battle plays out bit-identically with the log on
//!   or off.
//! - The log is off by default and never serialized, exported to TypeScript, or shown to a
//!   viewer: it is omniscient and exists for the bench only.

use crate::types::{ImpactKind, Point};

/// How the firer aimed the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShotAim {
    /// Aimed at a man he observed (or a heavy MG laid on one).
    Direct,
    /// Area fire on an explicit beaten-zone order, a group volley sector, or a heavy MG's zone.
    OrderedArea,
    /// Opportunistic area fire at a suspected contact from the firer's own threat memory.
    SuspectedArea,
}

/// One landed round.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotRecord {
    pub tick: u32,
    pub shooter_id: u32,
    /// Catalog id of the hand weapon, or of the emplaced weapon when `mounted`.
    pub weapon_id: &'static str,
    /// Fired from an emplaced crew-served weapon (heavy MG).
    pub mounted: bool,
    pub aim: ShotAim,
    /// The man the round was aimed at (direct fire only).
    pub intended_target_id: Option<u32>,
    pub origin: Point,
    /// Where the firer aimed: the intended target's position, or the sampled area point.
    pub aim_point: Point,
    pub impact: Point,
    pub impact_kind: ImpactKind,
    /// The man struck, if any; he need not be the intended target.
    pub hit_unit_id: Option<u32>,
    pub friendly_fire: bool,
}

/// What the fire path knows about a round before it lands (`FireContext::land_round`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShotIntent {
    pub weapon_id: &'static str,
    pub mounted: bool,
    pub aim: ShotAim,
    pub target_idx: Option<usize>,
    pub aim_point: Point,
}

#[cfg(test)]
#[path = "shot_log_tests.rs"]
mod tests;
