//! Read-only viewer queries on `Battle`: one-shot conveniences over `ViewerFrame` for groups,
//! objectives, mounts, impacts, contacts, inventories, morale, unit inspection, and the full and
//! filtered `Snapshot`.
//!
//! Invariant: nothing here mutates battle state; filtering is presentation-only (ADR 0011). Each
//! call computes the viewer's visibility once; a caller publishing several parts of one frame
//! builds a single `viewer_frame` instead.

use super::*;

impl Battle {
    /// Viewer-filtered group presentation cues (formation, heading, leader, reorg, volley).
    pub fn group_snapshots_for_viewer(&self, viewer: &Viewer) -> Vec<GroupSnapshot> {
        self.formations
            .group_snapshots_for_viewer(viewer, &self.units, self.tick)
    }
    /// Viewer-filtered territorial objective snapshots (ADR 0020 §5); read-only.
    pub fn objectives_for_viewer(&self, viewer: &Viewer) -> Vec<ObjectiveZoneSnapshot> {
        self.viewer_frame(viewer).objectives()
    }
    /// Viewer-filtered emplaced crew-served weapon snapshots (ADR 0022 §5); read-only.
    pub fn mounts_for_viewer(&self, viewer: &Viewer) -> Vec<EmplacedWeaponSnapshot> {
        self.viewer_frame(viewer).mounts()
    }
    /// Returns bounded recent impact events strictly newer than `after_tick`.
    pub fn impacts_since(&self, after_tick: u32) -> Vec<ImpactEvent> {
        self.impacts_since_for_viewer(&Viewer::AllSeeing, after_tick)
    }
    /// Returns bounded recent impact events newer than `after_tick`, omitting `origin` when the
    /// shooter is unseen by `viewer` (ADR 0011, Phase 12).
    pub fn impacts_since_for_viewer(&self, viewer: &Viewer, after_tick: u32) -> Vec<ImpactEvent> {
        self.viewer_frame(viewer).impacts_since(after_tick)
    }
    /// Writes fixed-stride little-endian binary records (`COMPACT_UNIT_BYTES` bytes per unit)
    /// for all units without serializing nested inventory JSON.
    pub fn write_compact_units(&self, out: &mut Vec<u8>) {
        self.write_compact_units_for_viewer(&Viewer::AllSeeing, out);
    }
    /// Writes fixed-stride binary records only for units visible under `viewer`, returning the
    /// number of unit records written (omitting unseen enemies in non-omniscient views).
    pub fn write_compact_units_for_viewer(&self, viewer: &Viewer, out: &mut Vec<u8>) -> usize {
        self.viewer_frame(viewer).write_compact_units(out)
    }
    /// Computes the deduplicated known enemy contacts for `viewer` (empty for `AllSeeing`).
    pub fn viewer_contacts(&self, viewer: &Viewer) -> Vec<ViewerContact> {
        if matches!(viewer, Viewer::AllSeeing) {
            return Vec::new();
        }
        self.viewer_frame(viewer).viewer_contacts()
    }
    /// Returns `(version, InventorySnapshot)` for `unit_id` only when its inventory version
    /// differs from `last_version` (pass `0` for initial fetch).
    pub fn unit_inventory_if_changed(
        &self,
        unit_id: u32,
        last_version: u32,
    ) -> Option<(u32, InventorySnapshot)> {
        self.unit_inventory_if_changed_for_viewer(&Viewer::AllSeeing, unit_id, last_version)
    }
    /// Viewer-gated variant of `unit_inventory_if_changed`; returns `None` for hidden and for
    /// visible enemies.
    pub fn unit_inventory_if_changed_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
        last_version: u32,
    ) -> Option<(u32, InventorySnapshot)> {
        self.viewer_frame(viewer)
            .unit_inventory_if_changed(unit_id, last_version)
    }
    /// Returns the inspected unit's currently known contacts (seen and reported, unexpired)
    /// for UI inspection in compact-snapshot mode.
    pub fn unit_contacts(&self, unit_id: u32) -> Option<Vec<ContactSnapshot>> {
        self.unit_contacts_for_viewer(&Viewer::AllSeeing, unit_id)
    }
    /// Viewer-gated variant of `unit_contacts`; hides contacts for unseen or hostile units.
    pub fn unit_contacts_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<Vec<ContactSnapshot>> {
        self.unit_contacts_and_morale_for_viewer(viewer, unit_id)
            .map(|(contacts, _)| contacts)
    }
    /// Viewer-gated live morale readout for the inspected unit in compact-snapshot mode
    /// (`None` for unseen or hostile units, and for units without a morale model).
    pub fn unit_morale_for_viewer(&self, viewer: &Viewer, unit_id: u32) -> Option<MoraleSnapshot> {
        self.unit_contacts_and_morale_for_viewer(viewer, unit_id)
            .and_then(|(_, morale)| morale)
    }
    /// Viewer-gated contacts and live morale readout computed in a single visibility pass.
    pub fn unit_contacts_and_morale_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<(Vec<ContactSnapshot>, Option<MoraleSnapshot>)> {
        self.unit_inspection_for_viewer(viewer, unit_id)
            .map(|inspection| (inspection.contacts, inspection.morale))
    }
    /// The inspected unit's viewer-gated readout (`ViewerFrame::unit_inspection`) in one
    /// visibility pass.
    pub fn unit_inspection_for_viewer(
        &self,
        viewer: &Viewer,
        unit_id: u32,
    ) -> Option<UnitContactsUpdate> {
        self.viewer_frame(viewer).unit_inspection(unit_id)
    }
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot_for_viewer(&Viewer::AllSeeing)
    }
    /// Presentation-only filtered snapshot for `viewer` (ADR 0011, Phase 12).
    /// Omits unseen enemies, clears hostile units' private contact memories, computes deduplicated
    /// `viewer_contacts`, and omits `origin` on impacts whose shooter is unseen.
    pub fn snapshot_for_viewer(&self, viewer: &Viewer) -> Snapshot {
        self.viewer_frame(viewer).snapshot()
    }
}
