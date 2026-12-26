//! Who an order can reach, and what the commander may be told about it as he gives it (ADR 0021 §6).
//!
//! Invariant: a refusal rests only on what the commander knows himself, who is in earshot and his
//! own order of battle. That a distant squad has nobody left to take an order comes back later as a
//! report (`dispatch.rs`).

use crate::{types::*, unit::Unit};

/// Refuses an order that `commander` knows nobody will receive.
pub(super) fn check(
    target: OrderTarget,
    scenario: &Scenario,
    units: &[Unit],
    commander: &Unit,
) -> Result<(), String> {
    match target {
        OrderTarget::NearbyVoice { radius_m }
            if voice_recipients(units, commander, radius_m)
                .next()
                .is_none() =>
        {
            Err("Nobody is close enough to hear this order.".into())
        }
        OrderTarget::Group { group_id }
            if listed_group_leader(scenario, units, group_id).is_none() =>
        {
            Err("This squad has no soldiers.".into())
        }
        _ => Ok(()),
    }
}

/// IDs of the soldiers fit to act who can hear `commander` call within `radius_m`, his command area
/// shaping both (`command.rs`).
pub(super) fn voice_recipients<'a>(
    units: &'a [Unit],
    commander: &'a Unit,
    radius_m: f64,
) -> impl Iterator<Item = u32> + 'a {
    units
        .iter()
        .filter(move |u| {
            let voice = crate::morale::noise::effective_voice_range(commander, u).min(radius_m);
            let (from, to) = (commander.nav.position, u.nav.position);
            u.placement.id != commander.placement.id
                && u.placement.faction == commander.placement.faction
                && u.is_combat_effective()
                && commander.combat.command_area.distance(from, to, voice) <= voice + 1e-9
        })
        .map(|u| u.placement.id)
}

/// The soldier who leads `group_id` on paper, fit to act or not: its designated leader, else its
/// first member, else the first member of a squad under it. `None` only for a group with no
/// soldiers at all, so it says nothing about losses.
pub(crate) fn listed_group_leader(
    scenario: &Scenario,
    units: &[Unit],
    group_id: u32,
) -> Option<u32> {
    let designated = scenario.group(group_id)?.leader;
    let in_group = |u: &&Unit| u.placement.group == Some(group_id);
    let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
    units
        .iter()
        .filter(in_group)
        .find(|u| Some(u.placement.id) == designated)
        .or_else(|| units.iter().find(in_group))
        .or_else(|| {
            units
                .iter()
                .find(|u| u.placement.group.is_some_and(|gid| subtree.contains(&gid)))
        })
        .map(|u| u.placement.id)
}
