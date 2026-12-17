//! A squad leader stays with his men under fire (BAL-1, 17 December 2026; provisional numbers):
//! while men of his squad are falling or pinned, he stops moving the squad, so it goes down and
//! fires where it is, as a 1914 firing line did when it could not advance further without
//! firing, instead of walking on to its ordered position while his men are shot. He moves on
//! again once nobody has been lost or pinned for a short while.
//!
//! Invariants:
//! - Reads only what the leader would know of his own squad: its members' state (down, broken,
//!   pinned). No RNG.
//! - Applies to the combat-effective leader of a group in a formation other than Loose, to a
//!   decision that would move him forward or about (Advancing, Searching, Investigating). Never
//!   to withdrawal, charges, routing, melee, or the player moving the commander himself.
//! - Close Order (`formationOverCover`) squads press on: that drill marched through fire.

use super::{FormationSystem, GroupFormationState};
use crate::{decisions::Decision, definitions::STEP, types::*, unit::Unit};

/// Seconds after a man of the squad falls or breaks during which its leader keeps it halted.
pub(crate) const HALT_AFTER_LOSS_SECONDS: f64 = 10.0;
/// Share of the leader's combat-effective followers pinned that halts the squad.
pub(crate) const HALT_PINNED_SHARE: f64 = 1.0 / 3.0;

/// Per-group state for the halt under fire.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HaltState {
    /// Combat-effective members at the last update.
    effective: usize,
    /// Tick a member last fell or broke.
    last_loss_tick: Option<u32>,
    /// Whether the leader holds the squad this tick.
    halted: bool,
}

fn pinned(u: &Unit) -> bool {
    u.morale
        .as_ref()
        .is_some_and(|m| m.kind() == MoraleStateKind::Pinned)
}

/// Updates `g`'s halt state for this tick, before decisions. A change asks the squad to decide
/// again at once, so the leader stops (or moves on) without waiting for his cadence.
pub(super) fn update(g: &mut GroupFormationState, units: &mut [Unit], lidx: usize, tick: u32) {
    let effective = g
        .members
        .iter()
        .filter(|&&i| units[i].is_combat_effective())
        .count();
    if effective < g.halt.effective {
        g.halt.last_loss_tick = Some(tick);
    }
    g.halt.effective = effective;
    let followers = effective.saturating_sub(1);
    let pinned_men = g
        .members
        .iter()
        .filter(|&&i| i != lidx && units[i].is_combat_effective() && pinned(&units[i]))
        .count();
    let window = (HALT_AFTER_LOSS_SECONDS / STEP).round() as u32;
    let recent_loss = g
        .halt
        .last_loss_tick
        .is_some_and(|t| tick.saturating_sub(t) <= window);
    let held_down = followers > 0 && pinned_men as f64 >= HALT_PINNED_SHARE * followers as f64;
    let halted = !units[lidx].doctrine.formation_over_cover && (recent_loss || held_down);
    if halted != g.halt.halted {
        for &i in &g.members {
            units[i].needs_decision = true;
        }
    }
    g.halt.halted = halted;
}

impl FormationSystem {
    /// `decision` for soldier `unit_idx`, held in place if he leads a squad halted under fire
    /// and `decision` would move him on. `enemy_in_range`: he sees an enemy within his engagement
    /// distance, so he holds Engaging rather than Defending.
    pub(crate) fn halt_under_fire(
        &self,
        unit_idx: usize,
        units: &[Unit],
        decision: Decision,
        enemy_in_range: bool,
    ) -> Decision {
        let moving_on = decision.goal.is_some()
            && matches!(
                decision.behavior,
                Behavior::Advancing | Behavior::Searching | Behavior::Investigating
            );
        if !self.enabled || !moving_on {
            return decision;
        }
        let Some(g) = self
            .unit_group_idx
            .get(unit_idx)
            .copied()
            .flatten()
            .map(|gidx| &self.groups[gidx])
        else {
            return decision;
        };
        if !g.halt.halted
            || g.active_formation == Formation::Loose
            || g.combat_effective_leader(units) != Some(unit_idx)
        {
            return decision;
        }
        let behavior = if enemy_in_range {
            Behavior::Engaging
        } else {
            Behavior::Defending
        };
        Decision::hold(behavior, decision.fallback_goal, decision.patrol_index)
    }
}

#[cfg(test)]
#[path = "halt_tests.rs"]
mod tests;
