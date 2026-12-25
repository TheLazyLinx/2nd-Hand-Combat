//! Presentation-only fog-of-war snapshot filtering (ADR 0011); viewer contact
//! deduplication lives in `contacts.rs`, impact filtering in `impacts.rs`.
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
//! - The Officer Mode commander sees his own side live only in his own line of sight; beyond it
//!   the soldiers, guns and squad cues shown are the last reported ones (`shown`).

mod contacts;
mod impacts;

use crate::{
    map, orders::FriendlyReports, perception::Sighting, terrain::Terrain, types::*, unit::Unit,
};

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

pub(crate) struct ViewerVisibility<'a> {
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
    /// Officer Mode's Commander view: what he knows of his own side beyond his sight. Set, only
    /// the friendly units he sees himself are in `visible_unit`.
    reports: Option<&'a FriendlyReports>,
    /// Commander view: he is told how his own men are holding up (`shows_morale`).
    knows_morale: bool,
}

impl<'a> ViewerVisibility<'a> {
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
                knows_morale: false,
                reports: None,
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
                        knows_morale: false,
                        reports: None,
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
                knows_morale: false,
                reports: None,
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
            knows_morale: matches!(viewer, Viewer::Commander { .. }),
            reports: None,
        }
    }

    /// Hides the commander's own side beyond his sight behind its last `reports`.
    pub(crate) fn with_reports(mut self, reports: &'a FriendlyReports) -> Self {
        for (idx, visible) in self.visible_unit.iter_mut().enumerate() {
            if self.friendly_unit[idx] && !self.viewer_unit_mask[idx] {
                *visible = reports.in_sight(idx);
            }
        }
        self.reports = Some(reports);
        self
    }

    /// True when even the viewer's own side is live only where he sees it (Commander view).
    #[inline]
    pub(crate) fn own_side_needs_sight(&self) -> bool {
        self.reports.is_some()
    }

    /// Gun `id` as last reported to the commander.
    pub(crate) fn reported_gun(&self, id: u32) -> Option<&EmplacedWeaponSnapshot> {
        self.reports?.gun(id)
    }

    /// Squad `group_id`'s cue as last reported to the commander.
    pub(crate) fn reported_cue(&self, group_id: u32) -> Option<&GroupSnapshot> {
        self.reports?.cue(group_id)
    }

    /// Soldier `idx` as the viewer may know him, and the tick that describes: `units[idx]` now
    /// while he is visible, else as last reported; `None` when the viewer knows nothing of him.
    #[inline]
    pub(crate) fn shown<'b>(
        &'b self,
        units: &'b [Unit],
        idx: usize,
        tick: u32,
    ) -> Option<(&'b Unit, u32)> {
        if self.is_index_visible(idx) {
            return Some((&units[idx], tick));
        }
        self.reports?.soldier(idx)
    }

    /// True when `shown` has something to show.
    #[inline]
    pub(crate) fn is_shown(&self, idx: usize) -> bool {
        self.is_index_visible(idx) || self.reports.is_some_and(|r| r.soldier(idx).is_some())
    }

    /// True while the viewer sees unit `idx` now.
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

    /// True when the viewer may see the unit's morale state, though not its exact morale: its owner,
    /// and Officer Mode's commander for his own side, as he sees it or as last reported.
    #[inline]
    pub(crate) fn shows_morale(&self, idx: usize) -> bool {
        self.is_viewer_unit(idx) || (self.knows_morale && self.shows_supply(idx))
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

    /// Number of units shown to this viewer (all of them for `AllSeeing`).
    pub(crate) fn shown_count(&self, unit_count: usize) -> usize {
        (0..unit_count).filter(|&idx| self.is_shown(idx)).count()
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
}
