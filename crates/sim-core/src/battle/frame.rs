//! `ViewerFrame`: one viewer's fog-of-war visibility, computed once and shared by every
//! viewer-filtered part of a published frame (compact units, impacts, contacts, objectives,
//! mounts, inspection, and the full `Snapshot`).
//!
//! Invariants:
//! - A frame borrows the battle immutably, so the battle cannot step or change while a frame
//!   exists, and the visibility it holds can never go stale.
//! - Every part is presentation-only (ADR 0011): building a frame never mutates battle state,
//!   consumes RNG, or alters outcomes.

use super::*;
use crate::fog::ViewerVisibility;

/// Viewer-filtered read access to one battle state, with visibility computed once.
pub struct ViewerFrame<'a> {
    battle: &'a Battle,
    viewer: &'a Viewer,
    vis: ViewerVisibility<'a>,
}

impl Battle {
    /// Computes `viewer`'s visibility once; query every filtered part of a frame through it.
    pub fn viewer_frame<'a>(&'a self, viewer: &'a Viewer) -> ViewerFrame<'a> {
        let mut vis = ViewerVisibility::compute(
            &self.scenario,
            &self.units,
            &self.post_observations,
            self.terrain.view(&self.scenario.map),
            self.tick,
            viewer,
        );
        if let Some(reports) = self.orders.friendly_reports(viewer, &self.units) {
            vis = vis.with_reports(reports);
        }
        ViewerFrame {
            battle: self,
            viewer,
            vis,
        }
    }
}

impl ViewerFrame<'_> {
    /// Applies the player's "Exact enemy health" option: with `exact` false, every filtered part
    /// of this frame withholds a visible enemy's HP (`AllSeeing` frames are unaffected).
    pub fn with_exact_enemy_hp(mut self, exact: bool) -> Self {
        self.vis.set_exact_enemy_hp(exact);
        self
    }

    fn all_seeing(&self) -> bool {
        matches!(self.viewer, Viewer::AllSeeing)
    }

    fn unit_index(&self, unit_id: u32) -> Option<usize> {
        let units = &self.battle.units;
        units
            .binary_search_by_key(&unit_id, |u| u.placement.id)
            .ok()
            .or_else(|| units.iter().position(|u| u.placement.id == unit_id))
    }

    /// Commander-relayed intel contacts merged into the viewer's own (Commander viewer only).
    fn intel_contacts(&self) -> Vec<ViewerContact> {
        if !matches!(self.viewer, Viewer::Commander { .. }) {
            return Vec::new();
        }
        self.battle
            .orders
            .intel()
            .map(|ci| ci.viewer_contacts(self.battle.tick))
            .unwrap_or_default()
    }

    /// Viewer-filtered group presentation cues (formation, heading, leader, reorg, volley); in
    /// Commander view, as last reported for a squad whose leader the commander does not see. Who
    /// led each of his own squads is not hidden from him: what became of them is (`units`).
    pub fn groups(&self) -> Vec<GroupSnapshot> {
        let b = self.battle;
        let mut cues = b
            .formations
            .group_snapshots_for_viewer(self.viewer, &b.units, b.tick);
        if self.vis.own_side_needs_sight() {
            for cue in &mut cues {
                let seen = cue
                    .leader_id
                    .is_some_and(|id| self.vis.is_id_visible(&b.units, id));
                if let Some(known) = self.vis.reported_cue(cue.group_id).filter(|_| !seen) {
                    *cue = known.clone();
                }
            }
        }
        for cue in &mut cues {
            cue.led_by = b.led_by(cue.group_id).to_vec();
        }
        cues
    }

    /// Viewer-filtered territorial objective snapshots (ADR 0020 §5).
    pub fn objectives(&self) -> Vec<ObjectiveZoneSnapshot> {
        let b = self.battle;
        b.objectives.snapshots_for_viewer(
            self.viewer,
            &self.vis,
            &b.units,
            b.terrain.view(&b.scenario.map),
            b.orders.intel(),
        )
    }

    /// Viewer-filtered emplaced crew-served weapon snapshots (ADR 0022 §5).
    pub fn terrain_delta(&self) -> &TerrainDelta {
        &self.battle.delta
    }

    pub fn mounts(&self) -> Vec<EmplacedWeaponSnapshot> {
        let b = self.battle;
        b.mounts.snapshots_for_viewer(
            self.viewer,
            &self.vis,
            &b.units,
            b.terrain.view(&b.scenario.map),
            b.tick,
        )
    }

    /// Viewer-filtered Officer Mode snapshot (`None` outside Officer Mode).
    pub fn officer(&self) -> Option<OfficerSnapshot> {
        self.battle.officer_snapshot_for_viewer(self.viewer)
    }

    /// Bounded recent impact events newer than `after_tick`, omitting `origin` when the shooter
    /// is unseen by the viewer (ADR 0011).
    pub fn impacts_since(&self, after_tick: u32) -> Vec<ImpactEvent> {
        let filtered: Vec<ImpactEvent> = self
            .battle
            .recent_impacts
            .iter()
            .filter(|event| event.tick > after_tick)
            .cloned()
            .collect();
        if self.all_seeing() {
            return filtered;
        }
        self.vis.filter_impacts(&filtered, &self.battle.units)
    }

    /// Writes fixed-stride binary records only for units visible to the viewer, returning the
    /// number of unit records written.
    pub fn write_compact_units(&self, out: &mut Vec<u8>) -> usize {
        let b = self.battle;
        crate::compact_snapshot::write_units(
            &b.units,
            &self.vis,
            b.mounts.enabled().then_some(&b.mounts),
            b.tick,
            out,
        )
    }

    /// Deduplicated known enemy contacts for the viewer (empty for `AllSeeing`).
    pub fn viewer_contacts(&self) -> Vec<ViewerContact> {
        if self.all_seeing() {
            return Vec::new();
        }
        let extra = self.intel_contacts();
        self.vis
            .viewer_contacts_with_extra(&self.battle.units, self.battle.tick, &extra)
    }

    /// `(version, InventorySnapshot)` for `unit_id` when its inventory version differs from
    /// `last_version` (pass `0` for the initial fetch); `None` for units the viewer cannot see
    /// and for visible enemies, whose inventory fog of war withholds.
    pub fn unit_inventory_if_changed(
        &self,
        unit_id: u32,
        last_version: u32,
    ) -> Option<(u32, InventorySnapshot)> {
        let idx = self.unit_index(unit_id)?;
        if !self.vis.shows_supply(idx) {
            return None;
        }
        let (unit, _) = self.vis.shown(&self.battle.units, idx, self.battle.tick)?;
        let version = unit.inventory.version();
        (version != last_version).then(|| (version, unit.inventory.snapshot()))
    }

    /// The inspected unit's readout: terrain, supply (withheld for a visible enemy), and, for the
    /// viewer's own units, contacts, morale, weapon status, and wound vitals. `None` when unseen.
    pub fn unit_inspection(&self, unit_id: u32) -> Option<UnitContactsUpdate> {
        let idx = self.unit_index(unit_id)?;
        let b = self.battle;
        crate::snapshot::unit_inspection(
            &b.units,
            idx,
            b.terrain.view(&b.scenario.map),
            b.tick,
            &self.vis,
        )
    }

    /// Presentation-only filtered snapshot (ADR 0011): omits unseen enemies, clears
    /// hostile units' private contact memories, and omits `origin` on unseen shooters' impacts.
    pub fn snapshot(&self) -> Snapshot {
        let b = self.battle;
        let units = crate::snapshot::build_unit_snapshots(
            &b.units,
            b.terrain.view(&b.scenario.map),
            b.tick,
            &self.vis,
        );
        let impacts = self.vis.filter_impacts(&b.recent_impacts, &b.units);
        let extra = self.intel_contacts();
        let viewer_contacts = self
            .vis
            .viewer_contacts_with_extra(&b.units, b.tick, &extra);
        Snapshot {
            tick: b.tick,
            elapsed: b.tick as f64 * crate::definitions::STEP,
            units,
            result: b.result.clone(),
            impacts,
            viewer_contacts,
            groups: self.groups(),
            objectives: self.objectives(),
            emplaced_weapons: self.mounts(),
            officer: self.officer(),
        }
    }
}
