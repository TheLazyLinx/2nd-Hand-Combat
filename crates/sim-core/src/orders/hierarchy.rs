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

/// The man who takes over when the active commander can no longer lead (ADR 0021 §9): the rest of
/// his command group, any other officer, a fit squad leader, whoever leads a squad now, and last
/// anyone still able to fight. Groups go by ID, lowest first.
pub(crate) fn pick_handover_successor(
    scenario: &Scenario,
    units: &[Unit],
    player_faction: u32,
    previous_id: u32,
) -> Option<u32> {
    let able = |u: &&Unit| {
        u.placement.id != previous_id
            && u.placement.faction == player_faction
            && u.is_combat_effective()
    };
    let listed_leader = |g: &GroupDefinition| {
        let id = g.leader?;
        units.iter().filter(able).find(|u| u.placement.id == id)
    };
    let mut squads: Vec<&GroupDefinition> = scenario
        .groups
        .iter()
        .filter(|g| g.faction == player_faction)
        .collect();
    squads.sort_by_key(|g| g.id);

    let command_group = squads
        .iter()
        .filter(|g| g.parent.is_none() && groups::is_command_group(scenario, g.id))
        .find_map(|g| {
            let member = |u: &&Unit| u.placement.group == Some(g.id);
            listed_leader(g).or_else(|| units.iter().filter(able).find(member))
        });
    let officer = || {
        let mut able = units.iter().filter(able);
        able.find(|u| u.placement.definition_id.contains("officer"))
    };
    // One whose wound sends him back has handed his squad over (`command::lead_order`).
    let squad_leader = || {
        let mut leaders = squads.iter().filter_map(|g| listed_leader(g));
        leaders.find(|u| !u.is_low_hp())
    };
    if let Some(u) = command_group.or_else(officer).or_else(squad_leader) {
        return Some(u.placement.id);
    }
    squads
        .iter()
        .filter_map(|g| combat_effective_group_leader(scenario, units, g.id))
        .find(|&id| id != previous_id)
        .or_else(|| units.iter().find(able).map(|u| u.placement.id))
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
