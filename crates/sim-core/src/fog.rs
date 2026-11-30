//! Presentation-only fog-of-war snapshot filtering and viewer contact deduplication (ADR 0011, Phase 12).
//!
//! Invariant:
//! - Every function here borrows battle state immutably (`&`); changing the `Viewer` can never
//!   mutate simulation state, consume RNG, or alter battle outcomes.
//! - In non-omniscient views (`Faction` or `Group`), snapshots omit live state for enemies that no
//!   living viewer unit currently sees, clear private enemy contact memories, and omit `origin`
//!   from impact events whose shooter is unseen.

use crate::{
    definitions::{STEP, TUNING},
    groups::ENGINE_MAX_GROUP_DEPTH,
    map,
    terrain::Terrain,
    types::*,
    unit::Unit,
};
use std::collections::{BTreeMap, HashSet};

pub(crate) struct ViewerVisibility {
    is_all_seeing: bool,
    viewer_faction: Option<u32>,
    viewer_units: Vec<usize>,
    visible_unit: Vec<bool>,
}

impl ViewerVisibility {
    pub(crate) fn compute(
        scenario: &Scenario,
        units: &[Unit],
        post_observations: &[Vec<usize>],
        terrain: Terrain<'_>,
        viewer: &Viewer,
    ) -> Self {
        if matches!(viewer, Viewer::AllSeeing) {
            return Self {
                is_all_seeing: true,
                viewer_faction: None,
                viewer_units: Vec::new(),
                visible_unit: Vec::new(),
            };
        }

        let (viewer_faction, viewer_units) = match viewer {
            Viewer::AllSeeing => unreachable!(),
            Viewer::Faction { faction_id } => {
                let vf = scenario.faction(*faction_id).map(|f| f.id);
                let indices = if vf.is_some() {
                    units
                        .iter()
                        .enumerate()
                        .filter_map(|(idx, u)| (u.placement.faction == *faction_id).then_some(idx))
                        .collect()
                } else {
                    Vec::new()
                };
                (vf, indices)
            }
            Viewer::Group { group_id } => {
                let Some(root) = scenario.group(*group_id) else {
                    return Self {
                        is_all_seeing: false,
                        viewer_faction: None,
                        viewer_units: Vec::new(),
                        visible_unit: vec![false; units.len()],
                    };
                };
                let vf = Some(root.faction);
                let subtree = group_subtree_ids(&scenario.groups, *group_id);
                let indices = units
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, u)| {
                        u.placement
                            .group
                            .is_some_and(|gid| subtree.contains(&gid))
                            .then_some(idx)
                    })
                    .collect();
                (vf, indices)
            }
        };

        let mut visible_unit = vec![false; units.len()];
        let Some(vf) = viewer_faction else {
            return Self {
                is_all_seeing: false,
                viewer_faction: None,
                viewer_units,
                visible_unit,
            };
        };

        // Friendly non-hostile units of the viewer's faction are always visible.
        for (idx, u) in units.iter().enumerate() {
            if !is_hostile(u.placement.faction, vf) {
                visible_unit[idx] = true;
            }
        }

        // Enemies are visible only when at least one living viewer unit currently sees them.
        for &v_idx in &viewer_units {
            let observer = &units[v_idx];
            if !observer.can_act() {
                continue;
            }
            if let Some(seen_list) = post_observations.get(v_idx) {
                for &seen_idx in seen_list {
                    if let Some(slot) = visible_unit.get_mut(seen_idx) {
                        *slot = true;
                    }
                }
            }
            // Also show dead and surrendered hostile bodies physically on the map that lie within
            // clear direct spotting sight of a living viewer unit, respecting target conspicuity
            // while keeping unseen distant casualties and prisoners hidden.
            let base_range = observer.def.spotting_range;
            for (j, target) in units.iter().enumerate() {
                let inactive_on_map =
                    target.vitals.hp <= 0.0 || (target.is_present() && target.is_surrendered());
                if visible_unit[j] || !inactive_on_map || !is_hostile(target.placement.faction, vf)
                {
                    continue;
                }
                let range = base_range * target.def.conspicuity;
                if observer.nav.position.distance(target.nav.position) <= range + 1e-6
                    && map::detectable_t(
                        terrain,
                        observer.nav.position,
                        target.nav.position,
                        observer.def,
                        target.def,
                        false,
                    )
                {
                    visible_unit[j] = true;
                }
            }
        }

        Self {
            is_all_seeing: false,
            viewer_faction,
            viewer_units,
            visible_unit,
        }
    }

    #[inline]
    pub(crate) fn is_all_seeing(&self) -> bool {
        self.is_all_seeing
    }

    #[inline]
    pub(crate) fn is_index_visible(&self, idx: usize) -> bool {
        self.is_all_seeing || self.visible_unit.get(idx).copied().unwrap_or(false)
    }

    #[inline]
    pub(crate) fn is_hostile_to_viewer(&self, unit_faction: u32) -> bool {
        self.viewer_faction
            .is_some_and(|vf| is_hostile(unit_faction, vf))
    }

    #[inline]
    pub(crate) fn visible_flags(&self) -> Option<&[bool]> {
        (!self.is_all_seeing).then_some(self.visible_unit.as_slice())
    }

    #[inline]
    pub(crate) fn viewer_faction(&self) -> Option<u32> {
        self.viewer_faction
    }

    pub(crate) fn is_id_visible(&self, units: &[Unit], unit_id: u32) -> bool {
        if self.is_all_seeing {
            return true;
        }
        let idx = units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
            .or_else(|| units.iter().position(|u| u.placement.id == unit_id));
        idx.is_some_and(|i| self.is_index_visible(i))
    }

    /// Computes the deduplicated union of living viewer units' current sightings and unexpired
    /// memories (`Seen` and `Reported`), keeping the freshest entry per enemy ID.
    pub(crate) fn viewer_contacts(
        &self,
        units: &[Unit],
        post_observations: &[Vec<usize>],
        tick: u32,
    ) -> Vec<ViewerContact> {
        if self.is_all_seeing {
            return Vec::new();
        }
        let mut by_enemy: BTreeMap<u32, ViewerContact> = BTreeMap::new();
        for &v_idx in &self.viewer_units {
            let observer = &units[v_idx];
            if !observer.can_act() {
                continue;
            }
            if let Some(seen_list) = post_observations.get(v_idx) {
                for &seen_idx in seen_list {
                    let enemy = &units[seen_idx];
                    if enemy.vitals.hp <= 0.0 {
                        continue;
                    }
                    let candidate = ViewerContact {
                        enemy_id: enemy.placement.id,
                        faction: enemy.placement.faction,
                        position: enemy.nav.position,
                        source: ContactSource::Seen,
                        currently_seen: true,
                        observed_tick: tick,
                        age_seconds: 0.0,
                        hops: 0,
                        error_radius: 0.0,
                    };
                    merge_contact(&mut by_enemy, candidate);
                }
            }
            for mem in observer.perception.threats_slice() {
                if tick.saturating_sub(mem.tick) > TUNING.memory_expiry_ticks {
                    continue;
                }
                let candidate = ViewerContact {
                    enemy_id: mem.id,
                    faction: mem.faction,
                    position: mem.position,
                    source: mem.source,
                    currently_seen: false,
                    observed_tick: mem.tick,
                    age_seconds: tick.saturating_sub(mem.tick) as f64 * STEP,
                    hops: mem.hops,
                    error_radius: mem.error_radius,
                };
                merge_contact(&mut by_enemy, candidate);
            }
        }
        by_enemy.into_values().collect()
    }

    /// Filters impact events for this viewer: omits `origin` when the shooter is unseen,
    /// clears `hit_unit_id` if the struck unit is hidden from the viewer, and drops unseen
    /// melee events so hidden close-combat positions never leak in multi-faction fog of war.
    pub(crate) fn filter_impacts(
        &self,
        impacts: &[ImpactEvent],
        units: &[Unit],
    ) -> Vec<ImpactEvent> {
        if self.is_all_seeing {
            return impacts.to_vec();
        }
        impacts
            .iter()
            .filter_map(|ev| {
                let shooter_visible = self.is_id_visible(units, ev.shooter_id);
                let hit_unit_id = ev.hit_unit_id.filter(|&id| self.is_id_visible(units, id));
                if ev.source == ImpactSource::Melee && !shooter_visible && hit_unit_id.is_none() {
                    return None;
                }
                Some(ImpactEvent {
                    tick: ev.tick,
                    shooter_id: ev.shooter_id,
                    source: ev.source,
                    origin: if shooter_visible { ev.origin } else { None },
                    impact: ev.impact,
                    kind: ev.kind,
                    hit_unit_id,
                    friendly_fire: ev.friendly_fire,
                })
            })
            .collect()
    }
}

fn merge_contact(by_enemy: &mut BTreeMap<u32, ViewerContact>, candidate: ViewerContact) {
    match by_enemy.get_mut(&candidate.enemy_id) {
        Some(existing) => {
            if is_fresher(&candidate, existing) {
                *existing = candidate;
            }
        }
        None => {
            by_enemy.insert(candidate.enemy_id, candidate);
        }
    }
}

fn is_fresher(candidate: &ViewerContact, existing: &ViewerContact) -> bool {
    if candidate.currently_seen != existing.currently_seen {
        return candidate.currently_seen;
    }
    if candidate.observed_tick != existing.observed_tick {
        return candidate.observed_tick > existing.observed_tick;
    }
    if candidate.source != existing.source {
        return candidate.source == ContactSource::Seen;
    }
    candidate.hops < existing.hops
}

/// Collects `root_group_id` and every descendant group ID in `groups`.
fn group_subtree_ids(groups: &[GroupDefinition], root_group_id: u32) -> HashSet<u32> {
    let mut ids = HashSet::new();
    ids.insert(root_group_id);
    for g in groups {
        let mut cursor = g.parent;
        let mut steps = 0usize;
        while let Some(pid) = cursor {
            if pid == root_group_id {
                ids.insert(g.id);
                break;
            }
            steps += 1;
            if steps > ENGINE_MAX_GROUP_DEPTH {
                break;
            }
            cursor = groups.iter().find(|p| p.id == pid).and_then(|p| p.parent);
        }
    }
    ids
}
