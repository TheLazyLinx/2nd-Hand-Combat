//! Fog-filtered emplaced-weapon snapshots (ADR 0022 §5).
//!
//! Invariant: hostile mounts appear only when spotted (a visible crewman, direct sight within
//! spotting cost, or a recent muzzle reveal), and their private internals (`loaded_rounds`,
//! `reserve_rounds`, `heat`, jam and reload state) are masked.

use super::{MountRuntime, MountSystem};
use crate::{fog::ViewerVisibility, map, terrain::Terrain, types::*, unit::Unit};

impl MountSystem {
    /// Fog-filtered mount snapshots for `viewer` (ADR 0022 §5).
    /// Non-omniscient viewers see friendly mounts in full and hostile mounts only when spotted
    /// (direct LOS, visible crewman, or recent muzzle reveal) with private internals masked.
    pub(crate) fn snapshots_for_viewer(
        &self,
        viewer: &Viewer,
        vis: &ViewerVisibility,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
    ) -> Vec<EmplacedWeaponSnapshot> {
        if !self.enabled {
            return Vec::new();
        }
        let all_seeing = matches!(viewer, Viewer::AllSeeing);
        let viewer_faction = match viewer {
            Viewer::AllSeeing => None,
            Viewer::Faction { faction_id } => Some(*faction_id),
            Viewer::Group { .. } | Viewer::Commander { .. } => vis
                .viewer_unit_indices()
                .first()
                .map(|&idx| units[idx].placement.faction),
        };
        let mut out = Vec::with_capacity(self.mounts.len());
        for m in &self.mounts {
            let friendly = all_seeing
                || m.faction
                    .zip(viewer_faction)
                    .is_some_and(|(mf, vf)| !is_hostile(mf, vf));
            if !friendly && !mount_visible_to_viewer(m, vis, units, terrain, tick) {
                continue;
            }
            let crew_ids: Vec<u32> = m
                .crew
                .iter()
                .filter(|&&idx| all_seeing || vis.is_index_visible(idx))
                .map(|&idx| units[idx].placement.id)
                .collect();
            out.push(EmplacedWeaponSnapshot {
                destroyed: m.destroyed,
                id: m.id,
                definition_id: m.spec.id.into(),
                position: m.position,
                facing_rad: m.facing_rad,
                traverse_half_arc_rad: m.spec.traverse_half_arc_rad(),
                state: m.state.kind(),
                faction: m.faction,
                assigned_group: m.assigned_group,
                gunner_id: m
                    .gunner
                    .filter(|&idx| all_seeing || vis.is_index_visible(idx))
                    .map(|idx| units[idx].placement.id),
                loader_id: m
                    .loader
                    .filter(|&idx| all_seeing || vis.is_index_visible(idx))
                    .map(|idx| units[idx].placement.id),
                crew_ids,
                loaded_rounds: friendly.then_some(m.loaded_rounds),
                reserve_rounds: friendly.then_some(m.reserve_rounds),
                heat: friendly.then_some(m.heat),
                jammed: friendly && m.jammed,
                overheated: friendly && tick < m.overheat_until_tick,
                clearing_jam: friendly && m.clearing_until_tick.is_some(),
                reloading: friendly && m.reloading_until_tick.is_some(),
                shots_fired: m.shots_fired,
            });
        }
        out
    }
}

fn mount_visible_to_viewer(
    m: &MountRuntime,
    vis: &ViewerVisibility,
    units: &[Unit],
    terrain: Terrain<'_>,
    tick: u32,
) -> bool {
    // Visible if any crewman is directly spotted by viewer's forces.
    if m.crew.iter().any(|&idx| vis.is_index_visible(idx)) {
        return true;
    }
    let revealed = tick < m.revealed_until_tick;
    let mount_height = m.spec.muzzle_height.max(0.45);
    for (idx, u) in units.iter().enumerate() {
        if !vis.is_viewer_unit(idx) || !u.can_act() {
            continue;
        }
        let d = u.nav.position.distance(m.position);
        if d > u.def.spotting_range {
            continue;
        }
        if !map::visible_t(
            terrain,
            u.nav.position,
            m.position,
            u.body().eye_height(),
            mount_height,
        ) {
            continue;
        }
        if revealed || d <= 2.0 {
            return true;
        }
        let spot_cost =
            map::spotting_cost_t(terrain, u.nav.position, m.position, u.body(), u.body());
        if spot_cost <= u.def.spotting_range + map::EPS {
            return true;
        }
    }
    false
}
