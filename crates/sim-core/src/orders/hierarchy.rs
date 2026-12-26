//! Officer Mode scenario validation, initial commander selection, and automatic 2IC handover
//! hierarchy (ADR 0021 §3, §9).

use crate::{groups, types::*, unit::Unit};
use std::collections::HashSet;

/// Validates optional `Scenario.officer_mode` configuration (ADR 0021 §3).
pub(crate) fn validate_officer_mode(
    s: &Scenario,
    faction_ids: &HashSet<u32>,
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    let Some(cfg) = &s.officer_mode else {
        return;
    };
    if !faction_ids.contains(&cfg.player_faction) {
        add(
            IssueCode::InvalidOfficerMode,
            "Officer Mode player faction is not in the scenario.".into(),
            None,
        );
    }
    if let Some(uid) = cfg.commander_unit_id {
        let valid_unit = s
            .units
            .iter()
            .any(|u| u.id == uid && u.faction == cfg.player_faction);
        if !valid_unit {
            add(
                IssueCode::InvalidOfficerMode,
                "Officer Mode starting commander must belong to the player faction.".into(),
                Some(uid),
            );
        }
    }
}

/// Resolves the starting physical commander unit ID at `Battle::new` (ADR 0021 §3).
pub(crate) fn pick_initial_commander(
    scenario: &Scenario,
    units: &[Unit],
    cfg: &OfficerModeConfig,
) -> Option<u32> {
    if let Some(uid) = cfg.commander_unit_id {
        if units
            .iter()
            .any(|u| u.placement.id == uid && u.placement.faction == cfg.player_faction)
        {
            return Some(uid);
        }
    }
    // Acting leader of the lowest-ID root group (`parent == None`) in `player_faction`.
    let mut root_groups: Vec<u32> = scenario
        .groups
        .iter()
        .filter(|g| g.faction == cfg.player_faction && g.parent.is_none())
        .map(|g| g.id)
        .collect();
    root_groups.sort_unstable();
    for gid in root_groups {
        if let Some(leader) = groups::acting_leader(&scenario.groups, units, gid) {
            return Some(leader);
        }
    }
    units
        .iter()
        .find(|u| u.placement.faction == cfg.player_faction && u.is_combat_effective())
        .or_else(|| {
            units
                .iter()
                .find(|u| u.placement.faction == cfg.player_faction)
        })
        .map(|u| u.placement.id)
}

/// Walks the player faction's command hierarchy to pick the next combat-effective 2IC successor
/// when the active commander becomes dead, Surrendered, Fled, or Broken (ADR 0021 §9).
pub(crate) fn pick_handover_successor(
    scenario: &Scenario,
    units: &[Unit],
    player_faction: u32,
    previous_id: u32,
) -> Option<u32> {
    // 1. Next combat-effective member of the player faction's root command group(s).
    let mut root_groups: Vec<&GroupDefinition> = scenario
        .groups
        .iter()
        .filter(|g| g.faction == player_faction && g.parent.is_none())
        .collect();
    root_groups.sort_by_key(|g| g.id);
    for g in &root_groups {
        if let Some(designated) = g.leader {
            if designated != previous_id
                && units
                    .iter()
                    .any(|u| u.placement.id == designated && u.is_combat_effective())
            {
                return Some(designated);
            }
        }
        if let Some(u) = units.iter().find(|u| {
            u.placement.id != previous_id
                && u.placement.group == Some(g.id)
                && u.is_combat_effective()
        }) {
            return Some(u.placement.id);
        }
    }
    // 2. Any other combat-effective officer unit in the player faction.
    if let Some(officer) = units.iter().find(|u| {
        u.placement.id != previous_id
            && u.placement.faction == player_faction
            && u.placement.definition_id.contains("officer")
            && u.is_combat_effective()
    }) {
        return Some(officer.placement.id);
    }
    // 3. Combat-effective acting leader of the lowest-ID subordinate group.
    let mut sub_groups: Vec<&GroupDefinition> = scenario
        .groups
        .iter()
        .filter(|g| g.faction == player_faction && g.parent.is_some())
        .collect();
    sub_groups.sort_by_key(|g| g.id);
    for g in &sub_groups {
        if let Some(leader_id) = combat_effective_group_leader(scenario, units, g.id) {
            if leader_id != previous_id {
                return Some(leader_id);
            }
        }
    }
    // 4. Lowest-ID combat-effective unit in the player faction.
    units
        .iter()
        .find(|u| {
            u.placement.id != previous_id
                && u.placement.faction == player_faction
                && u.is_combat_effective()
        })
        .map(|u| u.placement.id)
}

/// The combat-effective designated leader of `group_id`, else its lowest-ID combat-effective direct
/// member. A man whose wound sends him back comes last (`command::lead_order`).
pub(crate) fn combat_effective_own_leader(
    scenario: &Scenario,
    units: &[Unit],
    group_id: u32,
) -> Option<u32> {
    let listed = scenario.group(group_id)?.leader;
    units
        .iter()
        .filter(|u| u.placement.group == Some(group_id) && u.is_combat_effective())
        .min_by_key(|u| crate::command::lead_order(u, Some(u.placement.id) == listed))
        .map(|u| u.placement.id)
}

/// Returns the combat-effective designated/acting leader of `group_id` (falling back to the
/// lowest-ID combat-effective member in its subtree if `group_id` has no direct effective members).
pub(crate) fn combat_effective_group_leader(
    scenario: &Scenario,
    units: &[Unit],
    group_id: u32,
) -> Option<u32> {
    if let Some(uid) = combat_effective_own_leader(scenario, units, group_id) {
        return Some(uid);
    }
    let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
    units
        .iter()
        .find(|u| {
            u.placement.group.is_some_and(|gid| subtree.contains(&gid)) && u.is_combat_effective()
        })
        .map(|u| u.placement.id)
}
