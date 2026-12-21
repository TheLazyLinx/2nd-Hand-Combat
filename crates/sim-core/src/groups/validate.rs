//! Group tree validation (located errors) and non-blocking group warnings.

use super::*;
use crate::validation::{name_valid, NAME_MAX};

/// Validates recoverable ADR 0010 group rules and returns draft errors via `add`.
pub(crate) fn validate_groups(
    s: &Scenario,
    faction_ids: &HashSet<u32>,
    validate_overrides: &impl Fn(
        &DoctrineOverrides,
        Option<u32>,
        &mut dyn FnMut(IssueCode, String, Option<u32>),
    ),
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    for faction in &s.factions {
        validate_overrides(&faction.doctrine, None, add);
    }

    let mut group_map: HashMap<u32, &GroupDefinition> = HashMap::with_capacity(s.groups.len());
    for g in &s.groups {
        if group_map.insert(g.id, g).is_some() {
            add(
                IssueCode::DuplicateGroupId,
                format!("Group ID {} is duplicated.", g.id),
                None,
            );
        }
        if !name_valid(&g.name, NAME_MAX) {
            add(
                IssueCode::InvalidGroupName,
                format!("Group names must be non-empty and at most {NAME_MAX} characters."),
                None,
            );
        }
        if !faction_ids.contains(&g.faction) {
            add(
                IssueCode::UnknownGroupFaction,
                format!("Group `{}` references an unknown faction.", g.name),
                None,
            );
        }
        validate_overrides(&g.doctrine, None, add);
    }

    let mut unit_by_id: HashMap<u32, &UnitPlacement> = HashMap::with_capacity(s.units.len());
    for u in &s.units {
        unit_by_id.entry(u.id).or_insert(u);
    }

    for g in &s.groups {
        if let Some(parent_id) = g.parent {
            match group_map.get(&parent_id) {
                None => add(
                    IssueCode::UnknownGroupParent,
                    format!("Group `{}` references an unknown parent group.", g.name),
                    None,
                ),
                Some(parent) if parent.faction != g.faction => add(
                    IssueCode::GroupParentFactionMismatch,
                    format!(
                        "Group `{}` must belong to the same faction as its parent.",
                        g.name
                    ),
                    None,
                ),
                Some(_) => {}
            }
        }
        if let Some(leader_id) = g.leader {
            let valid_leader = unit_by_id
                .get(&leader_id)
                .is_some_and(|u| u.group == Some(g.id) && u.faction == g.faction);
            if !valid_leader {
                add(
                    IssueCode::InvalidGroupLeader,
                    format!(
                        "Designated leader #{} of group `{}` must be a direct member of that group.",
                        leader_id, g.name
                    ),
                    Some(leader_id),
                );
            }
        }
    }

    for u in &s.units {
        if let Some(group_id) = u.group {
            match group_map.get(&group_id) {
                None => add(
                    IssueCode::UnknownUnitGroup,
                    "Unit references an unknown group.".into(),
                    Some(u.id),
                ),
                Some(group) if group.faction != u.faction => add(
                    IssueCode::UnitGroupFactionMismatch,
                    "Unit must belong to the same faction as its group.".into(),
                    Some(u.id),
                ),
                Some(_) => {}
            }
        }
    }
}

/// Non-blocking draft warnings for empty groups and groups without a designated leader (ADR 0010).
pub(crate) fn group_warnings(s: &Scenario) -> Vec<AnalysisIssue> {
    let mut warnings = Vec::new();
    let mut seen = HashSet::with_capacity(s.groups.len());
    for g in &s.groups {
        if !seen.insert(g.id) {
            continue;
        }
        let has_members = s.units.iter().any(|u| u.group == Some(g.id));
        let has_children = s.groups.iter().any(|child| child.parent == Some(g.id));
        if !has_members && !has_children {
            warnings.push(AnalysisIssue {
                code: IssueCode::EmptyGroup,
                severity: IssueSeverity::Warning,
                message: format!("Group `{}` has no assigned soldiers or subgroups.", g.name),
                unit_id: None,
                position: None,
            });
        }
        if g.leader.is_none() {
            warnings.push(AnalysisIssue {
                code: IssueCode::GroupWithoutLeader,
                severity: IssueSeverity::Warning,
                message: format!("Group `{}` has no designated leader.", g.name),
                unit_id: None,
                position: None,
            });
        }
    }
    warnings
}
