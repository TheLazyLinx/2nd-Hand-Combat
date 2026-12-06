//! Recursive unit groups, doctrine inheritance resolution with per-field provenance,
//! group tree validation, and acting-leader queries (ADR 0010).
//!
//! Invariant: group parent chains are acyclic and bounded by `ENGINE_MAX_GROUP_DEPTH`;
//! doctrine resolution runs once at `Battle::new` and `analyze_scenario` so simulation loops
//! read flat `Doctrine` values with zero inheritance overhead.

use crate::{types::*, unit::Unit};
use std::collections::{HashMap, HashSet};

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

fn apply_with_provenance(
    effective: &mut Doctrine,
    provenance: &mut DoctrineProvenance,
    overrides: &DoctrineOverrides,
    source: &DoctrineSource,
) {
    if let Some(v) = overrides.engagement_distance {
        effective.engagement_distance = v;
        provenance.engagement_distance = source.clone();
    }
    if let Some(v) = overrides.fallback_hp {
        effective.fallback_hp = v;
        provenance.fallback_hp = source.clone();
    }
    if let Some(v) = overrides.position_preference {
        effective.position_preference = v;
        provenance.position_preference = source.clone();
    }
    if let Some(v) = overrides.route_preference {
        effective.route_preference = v;
        provenance.route_preference = source.clone();
    }
    if let Some(ref v) = overrides.grenades {
        effective.grenades = v.clone();
        provenance.grenades = source.clone();
    }
    if let Some(ref v) = overrides.medical {
        effective.medical = v.clone();
        provenance.medical = source.clone();
    }
    if let Some(v) = overrides.out_of_ammo_behavior {
        effective.out_of_ammo_behavior = v;
        provenance.out_of_ammo_behavior = source.clone();
    }
    if let Some(v) = overrides.fire_while_moving {
        effective.fire_while_moving = v;
        provenance.fire_while_moving = source.clone();
    }
    if let Some(v) = overrides.mission {
        effective.mission = v;
        provenance.mission = source.clone();
    }
    if let Some(v) = overrides.charge_distance {
        effective.charge_distance = v;
        provenance.charge_distance = source.clone();
    }
    if let Some(v) = overrides.bayonet {
        effective.bayonet = v;
        provenance.bayonet = source.clone();
    }
    if let Some(v) = overrides.max_shooters_per_target {
        effective.max_shooters_per_target = v;
        provenance.max_shooters_per_target = source.clone();
    }
    if let Some(v) = overrides.fire_at_suspected {
        effective.fire_at_suspected = v;
        provenance.fire_at_suspected = source.clone();
    }
    if let Some(v) = overrides.formation {
        effective.formation = v;
        provenance.formation = source.clone();
    }
    if let Some(v) = overrides.formation_spacing {
        effective.formation_spacing = v;
        provenance.formation_spacing = source.clone();
    }
    if let Some(v) = overrides.formation_over_cover {
        effective.formation_over_cover = v;
        provenance.formation_over_cover = source.clone();
    }
    if let Some(v) = overrides.fire_discipline {
        effective.fire_discipline = v;
        provenance.fire_discipline = source.clone();
    }
    if let Some(v) = overrides.fire_posture {
        effective.fire_posture = v;
        provenance.fire_posture = source.clone();
    }
    if let Some(v) = overrides.fire_while_rushing {
        effective.fire_while_rushing = v;
        provenance.fire_while_rushing = source.clone();
    }
    if let Some(v) = overrides.initiative {
        effective.initiative = v;
        provenance.initiative = source.clone();
    }
    if let Some(v) = overrides.deployment_inertia {
        effective.deployment_inertia = v;
        provenance.deployment_inertia = source.clone();
    }
}

/// Collects group ancestors from root down to `leaf_id` (inclusive), stopping safely if a draft
/// contains a missing parent, cycle, or depth overflow.
fn ancestor_chain(s: &Scenario, leaf_id: u32) -> Vec<&GroupDefinition> {
    let mut chain = Vec::new();
    let mut visited = HashSet::new();
    let mut cursor = Some(leaf_id);
    while let Some(id) = cursor {
        if chain.len() >= ENGINE_MAX_GROUP_DEPTH || !visited.insert(id) {
            break;
        }
        let Some(group) = s.group(id) else {
            break;
        };
        chain.push(group);
        cursor = group.parent;
    }
    chain.reverse();
    chain
}

/// Resolves effective doctrine and per-field provenance for a group:
/// `game default -> faction overrides -> ancestor groups (root to leaf)`.
pub fn resolve_group_doctrine(s: &Scenario, group_id: u32) -> (Doctrine, DoctrineProvenance) {
    let mut effective = crate::definitions::catalog().default_doctrine;
    let mut provenance = DoctrineProvenance::game_default();
    let Some(group) = s.group(group_id) else {
        return (effective, provenance);
    };
    if let Some(faction) = s.faction(group.faction) {
        let src = DoctrineSource::Faction {
            faction_id: faction.id,
            name: faction.name.clone(),
        };
        apply_with_provenance(&mut effective, &mut provenance, &faction.doctrine, &src);
    }
    for ancestor in ancestor_chain(s, group_id) {
        if ancestor.faction != group.faction {
            continue;
        }
        let src = DoctrineSource::Group {
            group_id: ancestor.id,
            name: ancestor.name.clone(),
        };
        apply_with_provenance(&mut effective, &mut provenance, &ancestor.doctrine, &src);
    }
    (effective, provenance)
}

/// Resolves effective doctrine and per-field provenance for a unit placement:
/// `game default -> faction overrides -> ancestor groups (root to leaf) -> unit overrides`.
pub fn resolve_unit_doctrine(s: &Scenario, unit: &UnitPlacement) -> (Doctrine, DoctrineProvenance) {
    let mut effective = crate::definitions::catalog().default_doctrine;
    let mut provenance = DoctrineProvenance::game_default();
    if let Some(faction) = s.faction(unit.faction) {
        let src = DoctrineSource::Faction {
            faction_id: faction.id,
            name: faction.name.clone(),
        };
        apply_with_provenance(&mut effective, &mut provenance, &faction.doctrine, &src);
    }
    if let Some(group_id) = unit.group {
        for ancestor in ancestor_chain(s, group_id) {
            if ancestor.faction != unit.faction {
                continue;
            }
            let src = DoctrineSource::Group {
                group_id: ancestor.id,
                name: ancestor.name.clone(),
            };
            apply_with_provenance(&mut effective, &mut provenance, &ancestor.doctrine, &src);
        }
    }
    let unit_src = DoctrineSource::Unit { unit_id: unit.id };
    apply_with_provenance(&mut effective, &mut provenance, &unit.doctrine, &unit_src);
    (effective, provenance)
}

pub(crate) fn resolve_all_unit_doctrines(s: &Scenario) -> Vec<ResolvedUnitDoctrine> {
    s.units
        .iter()
        .map(|u| {
            let (effective, provenance) = resolve_unit_doctrine(s, u);
            ResolvedUnitDoctrine {
                unit_id: u.id,
                effective,
                provenance,
            }
        })
        .collect()
}

pub(crate) fn resolve_all_group_doctrines(s: &Scenario) -> Vec<ResolvedGroupDoctrine> {
    let mut seen = HashSet::with_capacity(s.groups.len());
    s.groups
        .iter()
        .filter(|g| seen.insert(g.id))
        .map(|g| {
            let (effective, provenance) = resolve_group_doctrine(s, g.id);
            ResolvedGroupDoctrine {
                group_id: g.id,
                effective,
                provenance,
            }
        })
        .collect()
}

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
        if g.name.trim().is_empty() || g.name.len() > 64 {
            add(
                IssueCode::InvalidGroupName,
                "Group names must be non-empty and at most 64 characters.".into(),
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
