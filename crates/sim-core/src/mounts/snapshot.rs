//! Fog-filtered emplaced-weapon snapshots (ADR 0022 §5).
//!
//! Invariant: hostile mounts appear only when spotted (a visible crewman, direct sight within
//! spotting cost, or a recent muzzle reveal), a manned one not before it has fired, and their private internals (`loaded_rounds`,
//! `reserve_rounds`, `heat`, jam and reload state) are masked. In Commander view his own side's
//! guns out of his sight are shown as last reported (`orders/friendly.rs`).

use super::{MountRuntime, MountSystem};
use crate::{fog::ViewerVisibility, map, terrain::Terrain, types::*, unit::Unit};

impl MountSystem {
    /// Fog-filtered mount snapshots for `viewer` (ADR 0022 §5).
    /// Non-omniscient viewers see friendly mounts in full (the Officer Mode commander only those
    /// in sight or reported to him) and hostile mounts only when spotted
    /// (direct LOS, visible crewman, or recent muzzle reveal) with private internals masked. A
    /// manned hostile gun stays concealed until its first round.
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
            let concealed = !friendly && m.shots_fired == 0 && !m.crew.is_empty();
            if concealed
                || (!friendly || vis.own_side_needs_sight())
                    && !mount_visible_to_viewer(m, vis, units, terrain, tick)
            {
                out.extend(vis.reported_gun(m.id).cloned());
                continue;
            }
            let shown = |idx: usize| all_seeing || vis.is_shown(idx);
            out.push(snapshot_of(m, friendly, &shown, units, tick));
        }
        out
    }

    /// Every gun `faction` holds, in full.
    pub(crate) fn guns_of(
        &self,
        faction: u32,
        units: &[Unit],
        tick: u32,
    ) -> Vec<EmplacedWeaponSnapshot> {
        self.own_guns(faction)
            .map(|m| snapshot_of(m, true, &|_| true, units, tick))
            .collect()
    }

    /// What squad `group_id` tells its commander of its guns: those it owns or crews, in full,
    /// and `None` for each gun it still `held` when last heard of and the enemy has taken.
    pub(crate) fn guns_reported_by(
        &self,
        group_id: Option<u32>,
        held: &dyn Fn(u32) -> bool,
        units: &[Unit],
        faction: u32,
        tick: u32,
    ) -> Vec<(u32, Option<EmplacedWeaponSnapshot>)> {
        self.mounts
            .iter()
            .filter_map(|m| {
                if m.faction != Some(faction) {
                    return held(m.id).then_some((m.id, None));
                }
                let theirs = m.assigned_group == group_id
                    || m.crew.iter().any(|&i| units[i].placement.group == group_id);
                theirs.then(|| (m.id, Some(snapshot_of(m, true, &|_| true, units, tick))))
            })
            .collect()
    }

    /// The guns `observer` sees, or sees served by a soldier `in_sight`: in full when `faction`
    /// holds them, `None` when it does not.
    pub(crate) fn guns_seen_by(
        &self,
        observer: &Unit,
        in_sight: &dyn Fn(usize) -> bool,
        faction: u32,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
    ) -> Vec<(u32, Option<EmplacedWeaponSnapshot>)> {
        self.mounts
            .iter()
            .filter(|m| {
                m.crew.iter().any(|&i| in_sight(i)) || mount_seen_by(m, observer, terrain, tick)
            })
            .map(|m| {
                let own = m.faction == Some(faction);
                (
                    m.id,
                    own.then(|| snapshot_of(m, true, &|_| true, units, tick)),
                )
            })
            .collect()
    }

    fn own_guns(&self, faction: u32) -> impl Iterator<Item = &MountRuntime> {
        self.mounts
            .iter()
            .filter(move |m| m.faction == Some(faction))
    }
}

/// Gun `m` as it stands at `tick`: its crew the `shown` soldiers, its internals only when
/// `friendly`.
fn snapshot_of(
    m: &MountRuntime,
    friendly: bool,
    shown: &dyn Fn(usize) -> bool,
    units: &[Unit],
    tick: u32,
) -> EmplacedWeaponSnapshot {
    let id_of = |idx: usize| shown(idx).then(|| units[idx].placement.id);
    EmplacedWeaponSnapshot {
        destroyed: m.destroyed,
        id: m.id,
        known_tick: tick,
        definition_id: m.spec.id.into(),
        position: m.position,
        facing_rad: m.facing_rad,
        traverse_half_arc_rad: m.spec.traverse_half_arc_rad(),
        state: m.state.kind(),
        faction: m.faction,
        assigned_group: m.assigned_group,
        gunner_id: m.gunner.and_then(id_of),
        loader_id: m.loader.and_then(id_of),
        crew_ids: m.crew.iter().filter_map(|&idx| id_of(idx)).collect(),
        loaded_rounds: friendly.then_some(m.loaded_rounds),
        reserve_rounds: friendly.then_some(m.reserve_rounds),
        heat: friendly.then_some(m.heat),
        jammed: friendly && m.jammed,
        overheated: friendly && tick < m.overheat_until_tick,
        clearing_jam: friendly && m.clearing_until_tick.is_some(),
        reloading: friendly && m.reloading_until_tick.is_some(),
        shots_fired: m.shots_fired,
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
    units
        .iter()
        .enumerate()
        .any(|(idx, u)| vis.is_viewer_unit(idx) && mount_seen_by(m, u, terrain, tick))
}

/// True when `u` himself sees gun `m`.
fn mount_seen_by(m: &MountRuntime, u: &Unit, terrain: Terrain<'_>, tick: u32) -> bool {
    if !u.can_act() {
        return false;
    }
    let d = u.nav.position.distance(m.position);
    if d > u.spotting_range() {
        return false;
    }
    let mount_height = m.spec.muzzle_height.max(0.45);
    if !map::visible_t(
        terrain,
        u.nav.position,
        m.position,
        u.body().eye_height(),
        mount_height,
    ) {
        return false;
    }
    if tick < m.revealed_until_tick || d <= 2.0 {
        return true;
    }
    let spot_cost =
        map::spotting_cost_to_height_t(terrain, u.nav.position, m.position, u.body(), mount_height);
    spot_cost <= u.spotting_range() + map::EPS
}
