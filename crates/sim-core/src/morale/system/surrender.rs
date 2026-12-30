//! When a broken man gives himself up (ADR 0014 §6, amendments of 23 and 30 December 2026).
//!
//! - Caught in close combat, he always surrenders (ADR 0015 §7).
//! - Otherwise only an enemy he sees can take him, and only if he cannot run: he is held down by
//!   fire, his way out leads past an enemy close by, or he has no way out.
//! - Enough unbroken friends who can see him keep him from it: the enemy would have to deal with
//!   them first.
//!
//! Invariants: reads his own state, friendly state and currently seen hostiles only. No RNG.

use crate::{
    map, perception::Sighting, terrain::Terrain, types::Behavior, unit::Unit, world::WorldView,
};

/// Whether man `i` would surrender this tick if he is Broken. `seen` is sorted by distance.
pub(super) fn cornered(i: usize, world: WorldView<'_>, seen: Option<&Vec<Sighting>>) -> bool {
    let u = &world.units[i];
    let Some(m) = u.morale.as_ref() else {
        return false;
    };
    if u.melee.contact {
        return true;
    }
    let Some(seen) = seen else {
        return false;
    };
    let within = |range: f64| {
        let near = |s: &&Sighting| s.position.distance(u.nav.position) <= range;
        &seen[..seen.iter().take_while(near).count()]
    };
    let can_take_him = |enemies: &[Sighting]| {
        !enemies.is_empty() && !protected(i, world, enemies.len().min(m.spec.surrender_friends))
    };
    let held_down = m.suppression >= m.spec.pinned_above;
    if held_down && can_take_him(within(m.spec.pinned_surrender_range)) {
        return true;
    }
    // Only a completed search can tell us that there is no exit or that it is barred.
    // While he waits he may be running straight back, even past an enemy.
    if u.combat.behavior != Behavior::Routing || m.routing_planned_tick.is_none() {
        return false;
    }
    let close = within(m.spec.surrender_range);
    let blocked = match u.nav.goal {
        None => !m.heeds_leader,
        Some(goal) => {
            u.nav.route.is_following(goal)
                && close.iter().any(|s| bars_the_way(u, s, world.terrain))
        }
    };
    blocked && can_take_him(close)
}

/// `needed` unbroken friends near man `i` can see him.
fn protected(i: usize, world: WorldView<'_>, needed: usize) -> bool {
    let u = &world.units[i];
    let Some(radius) = u.morale.as_ref().map(|m| m.spec.surrender_friend_radius) else {
        return false;
    };
    let (pos, faction) = (u.nav.position, u.placement.faction);
    let height = u.body().target_heights()[1];
    let mut friends = 0;
    world
        .spatial
        .query_ally_radius(pos, radius, faction, |entry| {
            let (j, at) = (entry.index(), entry.position);
            if friends >= needed || j == i || entry.faction != faction || at.distance(pos) > radius
            {
                return;
            }
            let friend = &world.units[j];
            let eye = friend.body().eye_height();
            if friend.is_combat_effective() && map::visible_t(world.terrain, at, pos, eye, height) {
                friends += 1;
            }
        });
    friends >= needed
}

/// The way he means to run leads toward `enemy` in the open. A straight way does when it lies
/// within `surrender_escape_arc_degrees` of him; any other when it comes as near to him as that
/// one, where he can see it.
fn bars_the_way(u: &Unit, enemy: &Sighting, terrain: Terrain<'_>) -> bool {
    let Some(m) = u.morale.as_ref() else {
        return false;
    };
    let (pos, at) = (u.nav.position, enemy.position);
    let arc = m.spec.surrender_escape_arc_degrees.to_radians();
    let too_near = at.distance(pos) * arc.sin() + 1e-9;
    let (eye, height) = (enemy.body.eye_height(), u.body().target_heights()[1]);
    u.nav.route.legs(pos).any(|(from, to)| {
        let nearest = map::nearest_on_segment(from, to, at);
        nearest.distance(at) <= too_near && map::visible_t(terrain, at, nearest, eye, height)
    })
}
