//! Recursive unit groups, doctrine inheritance resolution with per-field provenance,
//! group tree validation, subtree and acting-leader queries (ADR 0010). `mod.rs` holds the engine
//! limits, structural checks, and the subtree and acting-leader queries; `inherit.rs` doctrine resolution; `validate.rs`
//! group tree validation and warnings.
//!
//! Invariant: group parent chains are acyclic and bounded by `ENGINE_MAX_GROUP_DEPTH`;
//! doctrine resolution runs once at `Battle::new` and `analyze_scenario` so simulation loops
//! read flat `Doctrine` values with zero inheritance overhead.

use crate::{types::*, unit::Unit};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

mod inherit;
mod validate;
pub use inherit::*;
pub(crate) use validate::*;

pub const ENGINE_MAX_GROUPS: usize = 2_048;
pub const ENGINE_MAX_GROUP_DEPTH: usize = 8;

/// Returns `true` when all supplied numeric override fields are finite.
pub(crate) fn overrides_finite(o: &DoctrineOverrides) -> bool {
    o.engagement_distance.is_none_or(f64::is_finite)
        && o.fallback_hp.is_none_or(f64::is_finite)
        && o.charge_distance.is_none_or(f64::is_finite)
        && o.formation_spacing.is_none_or(f64::is_finite)
        && o.deployment_inertia.is_none_or(f64::is_finite)
        && o.grenades
            .as_ref()
            .is_none_or(|g| g.max_distance.is_finite() && g.safety_margin.is_finite())
        && o.medical.as_ref().is_none_or(|m| {
            m.hp_threshold.is_finite()
                && m.safe_seconds.is_finite()
                && m.cooldown_seconds.is_finite()
        })
}

/// Structural safety checks on scenario groups and override finiteness.
/// Runs before terrain queries so malformed/cyclic trees never stall analysis or battle setup.
pub(crate) fn structural_group_problem(s: &Scenario) -> Option<(IssueCode, &'static str)> {
    if s.groups.len() > ENGINE_MAX_GROUPS {
        return Some((
            IssueCode::ExcessiveScenarioElements,
            "The draft contains too many factions, groups, units, loadouts, patrol points, or obstacles.",
        ));
    }
    if s.factions.iter().any(|f| !overrides_finite(&f.doctrine))
        || s.groups.iter().any(|g| !overrides_finite(&g.doctrine))
        || s.units.iter().any(|u| !overrides_finite(&u.doctrine))
    {
        return Some((
            IssueCode::NonFiniteValue,
            "Scenario coordinates and numeric values must be finite.",
        ));
    }
    let mut by_id: HashMap<u32, &GroupDefinition> = HashMap::with_capacity(s.groups.len());
    for g in &s.groups {
        if by_id.insert(g.id, g).is_some() {
            return Some((IssueCode::DuplicateGroupId, "Group IDs must be unique."));
        }
    }
    let mut visited = HashSet::new();
    for g in &s.groups {
        visited.clear();
        visited.insert(g.id);
        let mut depth = 1usize;
        let mut cursor = g.parent;
        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id) {
                return Some((
                    IssueCode::GroupCycle,
                    "Group parent hierarchy must not contain a cycle.",
                ));
            }
            let Some(parent) = by_id.get(&parent_id) else {
                break;
            };
            depth += 1;
            if depth > ENGINE_MAX_GROUP_DEPTH {
                return Some((
                    IssueCode::GroupDepthExceeded,
                    "Group nesting depth exceeds the engine limit (8 levels).",
                ));
            }
            cursor = parent.parent;
        }
    }
    None
}

/// `root` and every group below it, from `(group, parent)` pairs. One pass builds a child index and
/// a walk from `root` collects the subtree, so the cost is linear in the number of groups. Each ID is
/// visited once, so a malformed cycle cannot loop it (validation rejects cycles anyway). The set
/// iterates in ID order, so callers that loop over it stay deterministic.
pub(crate) fn subtree_ids(
    parents: impl IntoIterator<Item = (u32, Option<u32>)>,
    root: u32,
) -> BTreeSet<u32> {
    let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (id, parent) in parents {
        if let Some(parent) = parent {
            children.entry(parent).or_default().push(id);
        }
    }
    let mut ids = BTreeSet::from([root]);
    let mut frontier = vec![root];
    while let Some(group) = frontier.pop() {
        for &child in children.get(&group).map_or(&[][..], Vec::as_slice) {
            if ids.insert(child) {
                frontier.push(child);
            }
        }
    }
    ids
}

/// `root_group_id` and every descendant among the scenario's `groups`.
pub(crate) fn group_subtree_ids(groups: &[GroupDefinition], root_group_id: u32) -> BTreeSet<u32> {
    subtree_ids(groups.iter().map(|g| (g.id, g.parent)), root_group_id)
}

/// Whether `group_id` is a command group, with fewer men of its own than any squad directly under
/// it: its leader commands those squads rather than a squad of his own.
pub(crate) fn is_command_group(scenario: &Scenario, group_id: u32) -> bool {
    let men = |id: u32| {
        let own = scenario.units.iter().filter(|u| u.group == Some(id));
        own.count()
    };
    scenario
        .groups
        .iter()
        .filter(|g| g.parent == Some(group_id))
        .map(|g| men(g.id))
        .filter(|&n| n > 0)
        .min()
        .is_some_and(|smallest| men(group_id) < smallest)
}

/// Acting-leader query (ADR 0010): returns the designated leader if alive and a direct member of
/// `group_id`; otherwise returns the lowest unit ID among living direct members; else `None`.
/// Surrendered and fled units count as absent (ADR 0014); for legacy units this is `hp > 0.0`.
pub(crate) fn acting_leader(
    groups: &[GroupDefinition],
    units: &[Unit],
    group_id: u32,
) -> Option<u32> {
    let group = groups.iter().find(|g| g.id == group_id)?;
    if let Some(leader_id) = group.leader {
        if units.iter().any(|u| {
            u.can_act() && u.placement.id == leader_id && u.placement.group == Some(group_id)
        }) {
            return Some(leader_id);
        }
    }
    units
        .iter()
        .filter(|u| u.can_act() && u.placement.group == Some(group_id))
        .map(|u| u.placement.id)
        .min()
}

#[cfg(test)]
mod tests;
