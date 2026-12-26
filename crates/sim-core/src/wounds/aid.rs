//! Seeing to a comrade who lies bleeding (ADR 0023 Q1, amended 26 December 2026): who is free to
//! help, whose dressing is used, and which patient within arm's reach he takes.
//!
//! Invariants:
//! - A man helps from where he stands only in a lull (`item_actions`); one who was sent to a
//!   comrade (`battle::aid`, `CombatState::aiding`) needs only no fight around him.
//! - The wounded man's own dressing is used first, the helper's if he has none.
//! - Consumes no RNG.

use super::STANDARD_WOUNDS;
use crate::{
    definitions::{REVEAL_TICKS, STEP},
    inventory::ItemId,
    perception::Sighting,
    types::{is_hostile, ItemCategory},
    unit::Unit,
};

/// How far an idle man goes to a bleeding comrade.
pub(crate) const COMRADE_AID_DISTANCE_M: f64 = 10.0;
/// An enemy this close, seen or reported, keeps him at his post.
const ENEMY_NEAR_M: f64 = 100.0;
/// How long ago he must have fired last, and how long a report of a near enemy counts.
const QUIET_SECONDS: f64 = 10.0;

/// Whether the fight around `u` lets him leave his rifle for a comrade: he is not firing or under
/// fire, and knows of no enemy near him.
pub(crate) fn free_to_help(u: &Unit, observed: &[Sighting], tick: u32) -> bool {
    let recent = |at: u32| at > 0 && f64::from(tick.saturating_sub(at)) * STEP < QUIET_SECONDS;
    let near = |p| u.nav.position.distance(p) <= ENEMY_NEAR_M;
    let threats = u.perception.threats_slice();
    let known = || threats.iter().filter(|t| recent(t.tick));
    // Hit by somebody he has not made out: that enemy may be anywhere.
    let unseen_enemy = recent(u.perception.last_contact) && known().next().is_none();
    u.is_combat_effective()
        && u.doctrine.medical.aid_comrades
        && u.combat.dressing.is_none()
        && !u.is_bleeding()
        && !u.melee.contact
        && !recent(u.combat.revealed_until.saturating_sub(REVEAL_TICKS))
        && u.morale
            .as_ref()
            .is_none_or(|m| !m.pinned && m.suppression <= 0.0)
        && !observed.iter().any(|s| near(s.position))
        && !unseen_enemy
        && !known().any(|t| near(t.position))
}

/// Down and still bleeding: somebody should see to him.
pub(crate) fn needs_help(u: &Unit) -> bool {
    u.is_incapacitated() && u.is_bleeding()
}

/// The dressing `rescuer` would put on `patient`: the patient's own, or else his.
pub(crate) fn dressing_for(rescuer: &Unit, patient: &Unit) -> Option<ItemId> {
    let carried = |u: &Unit| u.inventory.find_usable_category(ItemCategory::Medical);
    carried(patient).or_else(|| carried(rescuer))
}

/// Uses up `item` from the patient's pack, or else the rescuer's; `false` if neither has it.
pub(crate) fn spend(units: &mut [Unit], rescuer: usize, patient: usize, item: ItemId) -> bool {
    [patient, rescuer]
        .into_iter()
        .any(|i| units[i].inventory.use_item_by_id(item).is_ok())
}

/// How close to a comrade he must be to bandage him.
pub(crate) fn reach(u: &Unit) -> f64 {
    u.vitals
        .wounds
        .as_ref()
        .map_or(STANDARD_WOUNDS.buddy_stabilize_radius, |w| {
            w.spec.buddy_stabilize_radius
        })
}

/// The nearest bleeding comrade within reach whom nobody has claimed this tick (ties go to the
/// lower index), and the dressing to use. `lull` says whether the fighting has paused for
/// `rescuer`; a man sent to a comrade does not wait for that.
pub(crate) fn select_buddy_stabilize(
    rescuer_idx: usize,
    rescuer: &Unit,
    units: &[Unit],
    claimed: &[usize],
    lull: bool,
) -> Option<(ItemId, usize)> {
    if !(lull || rescuer.combat.aiding.is_some())
        || !rescuer.combat.attack_ready()
        || rescuer.is_broken()
        || !rescuer.doctrine.medical.aid_comrades
    {
        return None;
    }
    let pos = rescuer.nav.position;
    let faction = rescuer.placement.faction;
    units
        .iter()
        .enumerate()
        .filter(|&(idx, ally)| {
            idx != rescuer_idx
                && needs_help(ally)
                && !claimed.contains(&idx)
                && !is_hostile(faction, ally.placement.faction)
        })
        .map(|(idx, ally)| (pos.distance(ally.nav.position), idx, ally))
        .filter(|&(distance, ..)| distance <= reach(rescuer))
        .filter_map(|(distance, idx, ally)| {
            dressing_for(rescuer, ally).map(|item| (distance, idx, item))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, idx, item)| (item, idx))
}
