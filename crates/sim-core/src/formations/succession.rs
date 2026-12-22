//! Who leads a squad from one tick to the next (ADR 0018 §5). A squad that changes leaders stalls
//! briefly, and the new leader carries on towards the patrol waypoint his predecessor was making
//! for. Every soldier starts with a waypoint of his own, which only matters while he leads, so
//! without this a squad could turn round and march home when its leader fell.
//!
//! Invariants:
//! - Reads and writes only the squad's own members. No RNG.
//! - Loose squads keep each man's own waypoint: they patrol as individuals.

use super::{GroupFormationState, LEADER_SUCCESSION_STALL_SECONDS};
use crate::{definitions::STEP, types::Formation, unit::Unit};

/// Records `leader_idx` as `g`'s leader this tick and hands him the squad's waypoint if he is new.
pub(super) fn update(
    g: &mut GroupFormationState,
    units: &mut [Unit],
    leader_idx: Option<usize>,
    tick: u32,
) {
    if g.last_leader_idx.is_some() && leader_idx != g.last_leader_idx {
        let stall = (LEADER_SUCCESSION_STALL_SECONDS / STEP).round() as u32;
        g.succession_until_tick = tick.saturating_add(stall);
        for &idx in &g.members {
            units[idx].needs_decision = true;
        }
    }
    if let Some(leader) = leader_idx {
        if leader_idx != g.last_leader_idx && g.active_formation != Formation::Loose {
            if let Some(waypoint) = g.waypoint {
                units[leader].nav.patrol_index = waypoint;
            }
        }
        // Kept while nobody is fit to lead, so a squad that rallies resumes its march.
        g.waypoint = Some(units[leader].nav.patrol_index);
    }
    g.last_leader_idx = leader_idx;
}

#[cfg(test)]
#[path = "succession_tests.rs"]
mod tests;
