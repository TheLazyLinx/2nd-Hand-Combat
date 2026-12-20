//! Presentation-only fog-of-war snapshot filtering (ADR 0011); viewer contact
//! deduplication lives in `contacts.rs`.
//!
//! Invariant:
//! - Every function here borrows battle state immutably (`&`); changing the `Viewer` can never
//!   mutate simulation state, consume RNG, or alter battle outcomes.
//! - In non-omniscient views (`Faction` or `Group`), snapshots omit live state for enemies that no
//!   living viewer unit currently sees, clear private enemy contact memories, and omit `origin`
//!   from impact events whose shooter is unseen.
//! - A visible enemy's inventory, sustainment, and mobility are withheld; units of the viewer's
//!   own faction (sibling groups included) keep them (`shows_supply`).
//! - With the player's "Exact enemy health" option off, a visible enemy's HP is withheld too
//!   (`shows_hp`).

mod contacts;

use crate::{map, perception::Sighting, terrain::Terrain, types::*, unit::Unit};

/// Confirms whether a held sighting is currently physically detectable before exposing live
/// enemy state to a non-omniscient viewer. Fresh sightings already passed `detectable_t`
/// this tick; held far sightings are verified against current geometry on snapshot publish so
/// an enemy that stepped behind solid cover falls back to its last-known contact instead.
#[inline]
fn sighting_visible_now(
    terrain: Terrain<'_>,
    observer: &Unit,
    target: &Unit,
    sighting: &Sighting,
    tick: u32,
) -> bool {
    if !target.can_act() {
        return false;
    }
    if sighting.fresh {
        return true;
    }
    let observer_range = observer.spotting_range();
    let range = observer_range * target.def.conspicuity;
    observer.nav.position.distance(target.nav.position) <= range + 1e-6
        && map::detectable_t(
            terrain,
            observer.nav.position,
            target.nav.position,
            observer.body(),
            observer_range,
            target.body(),
            tick < target.combat.revealed_until,
        )
}

pub(crate) struct ViewerVisibility {
    is_all_seeing: bool,
    viewer_units: Vec<usize>,
    viewer_unit_mask: Vec<bool>,
    visible_unit: Vec<bool>,
    /// Units not hostile to the viewer's faction. Their inventory, sustainment, and mobility are
    /// shown; a visible enemy's are withheld.
    friendly_unit: Vec<bool>,
    currently_seen_enemy: Vec<bool>,
    /// Whether a visible enemy's HP is shown; the player's "Exact enemy health" option.
    exact_enemy_hp: bool,
}

impl ViewerVisibility {
    pub(crate) fn compute(
        scenario: &Scenario,
        units: &[Unit],
        post_observations: &[Vec<Sighting>],
        terrain: Terrain<'_>,
        tick: u32,
        viewer: &Viewer,
    ) -> Self {
        if matches!(viewer, Viewer::AllSeeing) {
            return Self {
                is_all_seeing: true,
                viewer_units: Vec::new(),
                viewer_unit_mask: Vec::new(),
                visible_unit: Vec::new(),
                friendly_unit: Vec::new(),
                currently_seen_enemy: Vec::new(),
                exact_enemy_hp: true,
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
                        viewer_units: Vec::new(),
                        viewer_unit_mask: vec![false; units.len()],
                        visible_unit: vec![false; units.len()],
                        friendly_unit: vec![false; units.len()],
                        currently_seen_enemy: vec![false; units.len()],
                        exact_enemy_hp: true,
                    };
                };
                let vf = Some(root.faction);
                let subtree = crate::groups::group_subtree_ids(&scenario.groups, *group_id);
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
            Viewer::Commander { unit_id } => {
                let cmd_idx = units
                    .binary_search_by_key(unit_id, |u| u.placement.id)
                    .ok()
                    .or_else(|| units.iter().position(|u| u.placement.id == *unit_id));
                match cmd_idx {
                    Some(idx) => (Some(units[idx].placement.faction), vec![idx]),
                    None => (None, Vec::new()),
                }
            }
        };

        let mut viewer_unit_mask = vec![false; units.len()];
        for &idx in &viewer_units {
            if let Some(slot) = viewer_unit_mask.get_mut(idx) {
                *slot = true;
            }
        }
        let mut visible_unit = vec![false; units.len()];
        let mut currently_seen_enemy = vec![false; units.len()];
        let Some(vf) = viewer_faction else {
            return Self {
                is_all_seeing: false,
                viewer_units,
                viewer_unit_mask,
                friendly_unit: vec![false; units.len()],
                visible_unit,
                currently_seen_enemy,
                exact_enemy_hp: true,
            };
        };

        // Friendly non-hostile units of the viewer's faction are always visible.
        let friendly_unit: Vec<bool> = units
            .iter()
            .map(|u| !is_hostile(u.placement.faction, vf))
            .collect();
        visible_unit.copy_from_slice(&friendly_unit);

        // Enemies are visible only when at least one living viewer unit currently sees them.
        for &v_idx in &viewer_units {
            let observer = &units[v_idx];
            if !observer.can_act() {
                continue;
            }
            if let Some(seen_list) = post_observations.get(v_idx) {
                for s in seen_list {
                    if let Some(target) = units.get(s.index) {
                        if sighting_visible_now(terrain, observer, target, s, tick) {
                            visible_unit[s.index] = true;
                            currently_seen_enemy[s.index] = true;
                        }
                    }
                }
            }
            // Also show dead and surrendered hostile bodies physically on the map that lie within
            // clear direct spotting sight of a living viewer unit, respecting target conspicuity
            // while keeping unseen distant casualties and prisoners hidden.
            let base_range = observer.spotting_range();
            for (j, target) in units.iter().enumerate() {
                let inactive_on_map = target.is_dead()
                    || target.is_incapacitated()
                    || (target.is_present() && target.is_surrendered());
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
                        observer.body(),
                        base_range,
                        target.body(),
                        false,
                    )
                {
                    visible_unit[j] = true;
                }
            }
        }

        Self {
            is_all_seeing: false,
            viewer_units,
            viewer_unit_mask,
            visible_unit,
            friendly_unit,
            currently_seen_enemy,
            exact_enemy_hp: true,
        }
    }

    #[inline]
    pub(crate) fn is_index_visible(&self, idx: usize) -> bool {
        self.is_all_seeing || self.visible_unit.get(idx).copied().unwrap_or(false)
    }

    /// True when `viewer` owns the unit's private knowledge/status (all units for `AllSeeing`,
    /// faction units for `Faction`, and group-subtree units only for `Group`).
    #[inline]
    pub(crate) fn is_viewer_unit(&self, idx: usize) -> bool {
        self.is_all_seeing || self.viewer_unit_mask.get(idx).copied().unwrap_or(false)
    }

    /// True when the viewer may see the unit's inventory, sustainment, and mobility: every unit
    /// for `AllSeeing`, otherwise units not hostile to the viewer's faction (sibling groups
    /// included). A visible enemy's are withheld.
    #[inline]
    pub(crate) fn shows_supply(&self, idx: usize) -> bool {
        self.is_all_seeing || self.friendly_unit.get(idx).copied().unwrap_or(false)
    }

    /// Applies the player's "Exact enemy health" option (on by default).
    pub(crate) fn set_exact_enemy_hp(&mut self, exact: bool) {
        self.exact_enemy_hp = exact;
    }

    /// True when the viewer may see the unit's HP: always, unless the player turned exact enemy
    /// health off, in which case a visible enemy's HP is withheld (`AllSeeing` still shows it).
    #[inline]
    pub(crate) fn shows_hp(&self, idx: usize) -> bool {
        self.exact_enemy_hp || self.shows_supply(idx)
    }

    /// Number of units this viewer can see (all of them for `AllSeeing`).
    pub(crate) fn visible_count(&self, unit_count: usize) -> usize {
        if self.is_all_seeing {
            unit_count
        } else {
            self.visible_unit.iter().filter(|&&v| v).count()
        }
    }

    #[inline]
    pub(crate) fn viewer_unit_indices(&self) -> &[usize] {
        &self.viewer_units
    }

    #[inline]
    pub(crate) fn is_currently_seen_enemy(&self, idx: usize) -> bool {
        self.currently_seen_enemy.get(idx).copied().unwrap_or(false)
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
                    friendly_fire: if ev.source == ImpactSource::Blast {
                        ev.friendly_blast_victims
                            .iter()
                            .any(|&i| self.is_index_visible(i))
                    } else {
                        ev.friendly_fire
                    },
                    friendly_blast_victims: Vec::new(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[test]
fn blast_colour_only_reports_visible_friendly_victims() {
    let mut vis = ViewerVisibility {
        is_all_seeing: false,
        viewer_units: vec![],
        viewer_unit_mask: vec![],
        visible_unit: vec![false, true],
        friendly_unit: vec![],
        currently_seen_enemy: vec![],
        exact_enemy_hp: false,
    };
    for origin in [None, Some(Point::default())] {
        let mut blast = ImpactEvent {
            tick: 1,
            shooter_id: 0,
            source: ImpactSource::Blast,
            origin,
            impact: Point::default(),
            kind: ImpactKind::Blast,
            hit_unit_id: None,
            friendly_fire: true,
            friendly_blast_victims: vec![0],
        };
        for (victims, expected) in [(vec![0], false), (vec![1], true), (vec![0, 1], true)] {
            blast.friendly_blast_victims = victims;
            let filtered = vis.filter_impacts(std::slice::from_ref(&blast), &[]);
            assert_eq!(filtered[0].friendly_fire, expected);
            assert!(filtered[0].friendly_blast_victims.is_empty());
        }
        vis.is_all_seeing = true;
        blast.friendly_blast_victims = vec![0];
        assert!(vis.filter_impacts(&[blast], &[])[0].friendly_fire);
        vis.is_all_seeing = false;
    }
}
