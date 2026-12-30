//! Prisoners freed during a battle (ADR 0014 §6, amendment of 30 December 2026).
//!
//! - An unbroken friend who stays by a prisoner for a moment frees him, unless he sees an enemy
//!   near enough to guard him. The distances are those of surrender (`surrender.rs`): the friends
//!   who might have kept him from it, and the enemies who could take him.
//! - The freed man is like one who has just rallied: Shaken, fragile, and staying where he is until
//!   he gets a new order. He has his weapons back, and can be taken again.
//! - Nobody goes out of his way to free a prisoner.
//!
//! Invariants: reads friendly state and what the friends beside him see now, never an unseen enemy.
//! No RNG.

use super::MoraleSystem;
use crate::{
    definitions::STEP,
    map,
    morale::{Band, Rallied},
    perception::Sighting,
    types::Behavior,
    unit::Unit,
    world::WorldView,
};

/// Whether a friend is by prisoner `i`, and none of those by him sees a guard.
pub(super) fn can_be_freed(i: usize, world: WorldView<'_>, seen: &[Vec<Sighting>]) -> bool {
    let u = &world.units[i];
    let Some(spec) = u.morale.as_ref().map(|m| m.spec) else {
        return false;
    };
    let (pos, faction, radius) = (
        u.nav.position,
        u.placement.faction,
        spec.surrender_friend_radius,
    );
    let guard_range = spec.pinned_surrender_range.max(spec.surrender_range);
    let height = u.body().target_heights()[1];
    let guards = |s: &Sighting| {
        s.position.distance(pos) <= guard_range && world.units[s.index].is_combat_effective()
    };
    let (mut helped, mut guarded) = (false, false);
    world
        .spatial
        .query_ally_radius(pos, radius, faction, |entry| {
            let (j, at) = (entry.index(), entry.position);
            let friend = &world.units[j];
            if entry.faction != faction
                || at.distance(pos) > radius
                || !friend.is_combat_effective()
            {
                return;
            }
            let eye = friend.body().eye_height();
            if map::visible_t(world.terrain, at, pos, eye, height) {
                helped = true;
                guarded |= seen.get(j).is_some_and(|seen| seen.iter().any(guards));
            }
        });
    helped && !guarded
}

impl MoraleSystem {
    /// Frees prisoner `i` once he has been `helped` for long enough.
    pub(super) fn rescue(&mut self, i: usize, units: &mut [Unit], helped: bool, tick: u32) {
        let u = &mut units[i];
        let share_fallen = self.attrition.share_fallen(u.placement.group);
        let Some(m) = u.morale.as_mut() else {
            return;
        };
        if !helped {
            m.rescue_since = None;
            return;
        }
        let since = *m.rescue_since.get_or_insert(tick);
        if f64::from(tick - since) * STEP < m.spec.rescue_seconds - 1e-9 {
            return;
        }
        m.rescue_since = None;
        m.surrendered = false;
        m.band = Band::Shaken;
        m.morale = m.morale.max(m.spec.rally_morale);
        m.rallied = Some(Rallied { tick, share_fallen });
        // Nobody has shot at him since he gave himself up.
        (m.suppression, m.pinned) = (0.0, false);
        m.heeds_leader = false;
        self.leader_mourned[i] = false;
        u.combat.behavior = Behavior::Searching;
        u.needs_decision = true;
    }
}
