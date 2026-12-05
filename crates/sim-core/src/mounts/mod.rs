//! Crew-served heavy machine guns, physical mounts, malfunctions, and proficiencies (ADR 0022).
//!
//! Owns `MountSystem` runtime state, crew assignment & capture (`crew.rs`), burst firing &
//! cooling/jams (`fire.rs`), group movement orders that carry the gun (`group_move.rs`), catalog
//! specs (`spec.rs`), and scenario validation (`validation.rs`).
//!
//! Invariants:
//! - When `scenario.emplaced_weapons.is_empty()`, `MountSystem` stays disabled with zero per-tick
//!   work, zero RNG consumption, and bit-identical non-MG battle fingerprints.
//! - Fog-of-war snapshots hide unspotted enemy mounts completely and mask hostile internal state
//!   (`loaded_rounds`, `reserve_rounds`, `heat`).

mod crew;
mod fire;
mod group_move;
mod spec;
mod targeting;
pub(crate) mod validation;

#[cfg(test)]
mod tests;

pub(crate) use spec::{emplaced_weapon_definitions, mount_spec, MountSpec};

use crate::{
    ballistics::NearMiss, fog::ViewerVisibility, map, morale::events::SuppressionPads,
    perception::Sighting, spatial::SpatialGrid, terrain::Terrain, types::*, unit::Unit,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum MountState {
    Emplaced,
    Pivoting {
        target_facing_rad: f64,
        ready_tick: u32,
    },
    Packing {
        ready_tick: u32,
    },
    Packed,
    SettingUp {
        target_facing_rad: f64,
        ready_tick: u32,
    },
}

impl MountState {
    #[inline]
    pub(crate) const fn kind(self) -> MountStateKind {
        match self {
            Self::Emplaced => MountStateKind::Emplaced,
            Self::Pivoting { .. } => MountStateKind::Pivoting,
            Self::Packing { .. } => MountStateKind::Packing,
            Self::Packed => MountStateKind::Packed,
            Self::SettingUp { .. } => MountStateKind::SettingUp,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct MountRuntime {
    pub id: u32,
    pub spec: &'static MountSpec,
    pub position: Point,
    pub facing_rad: f64,
    pub state: MountState,
    pub faction: Option<u32>,
    pub assigned_group: Option<u32>,
    pub original_assigned_group: Option<u32>,
    pub gunner: Option<usize>,
    pub loader: Option<usize>,
    pub crew: Vec<usize>,
    pub takeover_ready_tick: u32,
    pub loaded_rounds: u32,
    pub reserve_rounds: u32,
    pub heat: f64,
    pub overheat_until_tick: u32,
    pub jammed: bool,
    pub clearing_until_tick: Option<u32>,
    pub reloading_until_tick: Option<u32>,
    pub cooldown_until_tick: u32,
    pub revealed_until_tick: u32,
    pub shots_fired: u32,
    pub relocate_order: Option<(Point, f64)>,
    /// Relocation ordered to the whole group (ADR 0022 §7): the squad keeps pace with the gun.
    pub relocate_with_group: bool,
    /// Set once the mount has had a gunner; an authored gun still waiting for its first crew is
    /// not "lost" for `HeavyMgJammedOrLost`.
    pub ever_crewed: bool,
    pub orient_order: Option<f64>,
    pub locked_facing: bool,
    pub beaten_zone_order: Option<(Point, f64)>,
}

/// Read-only movement/hold guidance handed to `decisions::decide_with` for a crewman.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MountDirective {
    pub move_to: Option<Point>,
    pub hold: bool,
}

pub(crate) struct MountSystem {
    enabled: bool,
    mounts: Vec<MountRuntime>,
    unit_crewing: Vec<Option<usize>>,
    unit_speed_mult: Vec<f64>,
    combined_speed_mult: Vec<f64>,
}

impl MountSystem {
    pub(crate) fn new(scenario: &Scenario, unit_count: usize) -> Self {
        let enabled = !scenario.emplaced_weapons.is_empty();
        if !enabled {
            return Self {
                enabled: false,
                mounts: Vec::new(),
                unit_crewing: Vec::new(),
                unit_speed_mult: Vec::new(),
                combined_speed_mult: Vec::new(),
            };
        }
        let mut mounts: Vec<MountRuntime> = scenario
            .emplaced_weapons
            .iter()
            .filter_map(|p| {
                let sp = mount_spec(&p.definition_id)?;
                let loaded = p.ammo_rounds.min(sp.feed_capacity);
                let reserve = p.ammo_rounds.saturating_sub(loaded);
                let state = match p.initial_state {
                    MountStateKind::Packed => MountState::Packed,
                    _ => MountState::Emplaced,
                };
                Some(MountRuntime {
                    id: p.id,
                    spec: sp,
                    position: p.position,
                    facing_rad: crew::normalize_angle(p.facing_rad),
                    state,
                    faction: p.initial_faction.or_else(|| {
                        p.assigned_group
                            .and_then(|gid| scenario.group(gid).map(|g| g.faction))
                    }),
                    assigned_group: p.assigned_group,
                    original_assigned_group: p.assigned_group,
                    gunner: None,
                    loader: None,
                    crew: Vec::new(),
                    takeover_ready_tick: 0,
                    loaded_rounds: loaded,
                    reserve_rounds: reserve,
                    heat: 0.0,
                    overheat_until_tick: 0,
                    jammed: false,
                    clearing_until_tick: None,
                    reloading_until_tick: None,
                    cooldown_until_tick: 0,
                    revealed_until_tick: 0,
                    shots_fired: 0,
                    relocate_order: None,
                    relocate_with_group: false,
                    ever_crewed: false,
                    orient_order: None,
                    locked_facing: false,
                    beaten_zone_order: None,
                })
            })
            .collect();
        mounts.sort_by_key(|m| m.id);
        Self {
            enabled: !mounts.is_empty(),
            mounts,
            unit_crewing: vec![None; unit_count],
            unit_speed_mult: vec![1.0; unit_count],
            combined_speed_mult: vec![1.0; unit_count],
        }
    }

    #[inline]
    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    /// True when `unit_idx` is currently assigned to crew any mount (compact snapshot bit 7).
    #[inline]
    pub(crate) fn is_crewing(&self, unit_idx: usize) -> bool {
        self.enabled && self.unit_crewing.get(unit_idx).copied().flatten().is_some()
    }

    /// True when `unit_idx` is the seated gunner actively manning a non-packed emplaced mount
    /// (suppresses personal sidearm/rifle firing in `item_actions::select`).
    #[inline]
    pub(crate) fn is_active_gunner(&self, unit_idx: usize, units: &[Unit]) -> bool {
        if !self.enabled {
            return false;
        }
        let Some(m_idx) = self.unit_crewing.get(unit_idx).copied().flatten() else {
            return false;
        };
        let m = &self.mounts[m_idx];
        m.gunner == Some(unit_idx)
            && m.state.kind() != MountStateKind::Packed
            && units[unit_idx].nav.position.distance(m.position) <= crew::SEAT_RADIUS_M
    }

    /// Combines formation speed multipliers with packed-MG drag speed multipliers without allocating.
    pub(crate) fn combine_speed_multipliers<'a>(
        &'a mut self,
        formation_mults: &'a [f64],
    ) -> &'a [f64] {
        if !self.enabled {
            return formation_mults;
        }
        let n = self.unit_speed_mult.len();
        self.combined_speed_mult.resize(n, 1.0);
        for i in 0..n {
            let fm = formation_mults.get(i).copied().unwrap_or(1.0);
            self.combined_speed_mult[i] = fm * self.unit_speed_mult[i];
        }
        &self.combined_speed_mult
    }

    /// Runs before tactical decisions: refreshes crew, takeover/capture, mount timers, drag speed.
    pub(crate) fn step_pre_decisions(&mut self, units: &mut [Unit], tick: u32) {
        if !self.enabled {
            return;
        }
        if self.unit_crewing.len() != units.len() {
            self.unit_crewing.resize(units.len(), None);
            self.unit_speed_mult.resize(units.len(), 1.0);
        }
        crew::step_crew_and_states(
            &mut self.mounts,
            units,
            &mut self.unit_crewing,
            &mut self.unit_speed_mult,
            tick,
        );
        for m in &mut self.mounts {
            m.ever_crewed |= m.gunner.is_some();
        }
        group_move::pace_squads(
            &self.mounts,
            units,
            &self.unit_crewing,
            &mut self.unit_speed_mult,
        );
    }

    /// Syncs `Packed` mount coordinates to their carrying gunner after movement.
    pub(crate) fn sync_after_movement(&mut self, units: &[Unit]) {
        if !self.enabled {
            return;
        }
        for m in &mut self.mounts {
            if m.state.kind() == MountStateKind::Packed {
                if let Some(g) = m.gunner {
                    m.position = units[g].nav.position;
                }
            }
        }
    }

    /// Movement/hold directive for a unit assigned to a mount (returns `None` when not crewing).
    pub(crate) fn directive(
        &self,
        unit_idx: usize,
        units: &[Unit],
        terrain: Terrain<'_>,
    ) -> Option<MountDirective> {
        if !self.enabled {
            return None;
        }
        let m_idx = self.unit_crewing.get(unit_idx).copied().flatten()?;
        crew::unit_directive(&self.mounts[m_idx], unit_idx, units, terrain)
    }

    /// Applies a delivered squad/mount order (`OrientEmplaced`, `RelocateEmplaced`,
    /// `FireOnBeatenZone`, and group movement orders via `group_move`) to matching emplaced
    /// weapon(s) (ADR 0022 §6–§7).
    pub(crate) fn apply_order(
        &mut self,
        group_id: Option<u32>,
        faction: u32,
        payload: OrderPayload,
    ) -> bool {
        if !self.enabled {
            return false;
        }
        let mut matched = false;
        for m in &mut self.mounts {
            if m.faction.is_some_and(|f| f != faction) {
                continue;
            }
            match payload {
                OrderPayload::OrientEmplaced {
                    mount_id,
                    target_point,
                } if m.id == mount_id => {
                    let bearing =
                        (target_point.y - m.position.y).atan2(target_point.x - m.position.x);
                    m.orient_order = Some(crew::normalize_angle(bearing));
                    m.locked_facing = true;
                    m.beaten_zone_order = None;
                    matched = true;
                }
                OrderPayload::RelocateEmplaced {
                    mount_id,
                    destination,
                    facing_rad,
                } if m.id == mount_id => {
                    m.relocate_order = Some((destination, crew::normalize_angle(facing_rad)));
                    m.relocate_with_group = false;
                    m.locked_facing = true;
                    m.beaten_zone_order = None;
                    matched = true;
                }
                OrderPayload::FireOnBeatenZone { center, radius }
                    if group_id.is_some() && m.assigned_group == group_id =>
                {
                    m.beaten_zone_order = Some((center, radius));
                    m.locked_facing = false;
                    matched = true;
                }
                _ if group_id.is_some() && m.assigned_group == group_id => {
                    matched |= group_move::apply_group_order(m, payload);
                }
                _ => {}
            }
        }
        matched
    }

    /// True when any heavy MG assigned to `subtree` is captured, has lost its gunner, or is jammed
    /// without a trained (`HeavyMg`) gunner able to clear it (ADR 0024 §3 `HeavyMgJammedOrLost`).
    /// A gun that has never been crewed yet (e.g. at battle start) is not lost.
    pub(crate) fn group_mg_jammed_or_lost(
        &self,
        group_faction: u32,
        subtree: &std::collections::HashSet<u32>,
        units: &[Unit],
    ) -> bool {
        if !self.enabled {
            return false;
        }
        self.mounts.iter().any(|m| {
            let belongs = m
                .original_assigned_group
                .or(m.assigned_group)
                .is_some_and(|gid| subtree.contains(&gid));
            if !belongs {
                return false;
            }
            let lost_control =
                m.faction != Some(group_faction) || (m.ever_crewed && m.gunner.is_none());
            let jammed_unclearable = m.jammed
                && !m
                    .gunner
                    .is_some_and(|g| units[g].has_proficiency(WeaponProficiency::HeavyMg));
            lost_control || jammed_unclearable
        })
    }

    /// Runs emplaced MG cooling, jams, reloads, and grazing bursts inside the combat stage.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_combat(
        &mut self,
        units: &mut [Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        observations: &[Vec<Sighting>],
        rng: &mut u64,
        tick: u32,
        pads: SuppressionPads,
        near_misses: &mut Vec<NearMiss>,
        suppression_scratch: &mut Vec<(usize, f64)>,
        hits: &mut Vec<crate::wounds::IncomingHit>,
        impacts: &mut Vec<ImpactEvent>,
        compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
    ) {
        if !self.enabled {
            return;
        }
        fire::step_combat(
            &mut self.mounts,
            units,
            spatial,
            terrain,
            observations,
            rng,
            tick,
            pads,
            near_misses,
            suppression_scratch,
            hits,
            impacts,
            compliance_out,
        );
    }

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

    #[cfg(test)]
    pub(crate) fn mounts_for_test(&self) -> &[MountRuntime] {
        &self.mounts
    }

    #[cfg(test)]
    pub(crate) fn mounts_mut_for_test(&mut self) -> &mut [MountRuntime] {
        &mut self.mounts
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
            u.def.eye_height,
            mount_height,
        ) {
            continue;
        }
        if revealed || d <= 2.0 {
            return true;
        }
        let spot_cost = map::spotting_cost_t(terrain, u.nav.position, m.position, u.def, u.def);
        if spot_cost <= u.def.spotting_range + map::EPS {
            return true;
        }
    }
    false
}
