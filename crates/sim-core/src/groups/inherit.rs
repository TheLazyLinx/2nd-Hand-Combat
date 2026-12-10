//! Doctrine inheritance along a group's ancestor chain with per-field provenance.

use super::*;

macro_rules! apply_with_provenance_impl {
    ($($field:ident),*) => {
        /// Applies `overrides` onto `effective`, recording `source` as each set field's origin.
        pub(super) fn apply_with_provenance(
            effective: &mut Doctrine,
            provenance: &mut DoctrineProvenance,
            overrides: &DoctrineOverrides,
            source: &DoctrineSource,
        ) {
            let DoctrineOverrides { $($field),* } = overrides;
            $(
                if let Some(v) = $field {
                    effective.$field = v.clone();
                    provenance.$field = source.clone();
                }
            )*
        }
    };
}
crate::types::with_doctrine_fields!(apply_with_provenance_impl);

/// Collects group ancestors from root down to `leaf_id` (inclusive), stopping safely if a draft
/// contains a missing parent, cycle, or depth overflow.
pub(super) fn ancestor_chain(s: &Scenario, leaf_id: u32) -> Vec<&GroupDefinition> {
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

/// `game default -> faction overrides -> ancestor groups of `group_id` (root to leaf)`, skipping
/// ancestors of another faction. Shared by the group and unit resolvers, which differ only in
/// where the faction comes from and what follows.
fn resolve_inherited(
    s: &Scenario,
    faction_id: u32,
    group_id: Option<u32>,
) -> (Doctrine, DoctrineProvenance) {
    let mut effective = crate::definitions::default_doctrine();
    let mut provenance = DoctrineProvenance::game_default();
    if let Some(faction) = s.faction(faction_id) {
        let src = DoctrineSource::Faction {
            faction_id: faction.id,
            name: faction.name.clone(),
        };
        apply_with_provenance(&mut effective, &mut provenance, &faction.doctrine, &src);
    }
    if let Some(group_id) = group_id {
        for ancestor in ancestor_chain(s, group_id) {
            if ancestor.faction != faction_id {
                continue;
            }
            let src = DoctrineSource::Group {
                group_id: ancestor.id,
                name: ancestor.name.clone(),
            };
            apply_with_provenance(&mut effective, &mut provenance, &ancestor.doctrine, &src);
        }
    }
    (effective, provenance)
}

/// Resolves effective doctrine and per-field provenance for a group:
/// `game default -> faction overrides -> ancestor groups (root to leaf)`. An unknown group gets
/// the game default.
pub fn resolve_group_doctrine(s: &Scenario, group_id: u32) -> (Doctrine, DoctrineProvenance) {
    match s.group(group_id) {
        Some(group) => resolve_inherited(s, group.faction, Some(group_id)),
        None => (
            crate::definitions::default_doctrine(),
            DoctrineProvenance::game_default(),
        ),
    }
}

/// Resolves effective doctrine and per-field provenance for a unit placement:
/// `game default -> faction overrides -> ancestor groups (root to leaf) -> unit overrides`. The
/// faction is the unit's own; an unknown group contributes nothing.
pub fn resolve_unit_doctrine(s: &Scenario, unit: &UnitPlacement) -> (Doctrine, DoctrineProvenance) {
    let (mut effective, mut provenance) = resolve_inherited(s, unit.faction, unit.group);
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
