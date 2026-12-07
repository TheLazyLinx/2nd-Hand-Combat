//! Doctrine inheritance along a group's ancestor chain with per-field provenance.

use super::*;

pub(super) fn apply_with_provenance(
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
    if let Some(v) = overrides.fire_tempo {
        effective.fire_tempo = v;
        provenance.fire_tempo = source.clone();
    }
    if let Some(v) = overrides.tempo_latitude {
        effective.tempo_latitude = v;
        provenance.tempo_latitude = source.clone();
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

/// Resolves effective doctrine and per-field provenance for a group:
/// `game default -> faction overrides -> ancestor groups (root to leaf)`.
pub fn resolve_group_doctrine(s: &Scenario, group_id: u32) -> (Doctrine, DoctrineProvenance) {
    let mut effective = crate::definitions::default_doctrine();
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
    let mut effective = crate::definitions::default_doctrine();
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
