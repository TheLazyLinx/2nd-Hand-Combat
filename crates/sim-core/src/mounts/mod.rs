//! Crew-served heavy machine guns, physical mounts, malfunctions, and proficiencies (ADR 0022).
//!
//! Owns `MountSystem` runtime state, crew assignment & capture (`crew/`), target choice &
//! cooling/jams (`fire.rs`), a field gun's shells (`shell.rs`), bursts at the cyclic rate (`burst.rs`, ADR 0029), group movement
//! orders that carry the gun (`group_move.rs`), which delivered orders reach which gun
//! (`orders.rs`), catalog specs (`spec.rs`), fog-filtered
//! snapshots (`snapshot.rs`), and scenario validation (`validation.rs`).
//!
//! Invariants:
//! - When `scenario.emplaced_weapons.is_empty()`, `MountSystem` stays disabled with zero per-tick
//!   work, zero RNG consumption, and bit-identical non-MG battle fingerprints.
//! - Fog-of-war snapshots hide unspotted enemy mounts completely and mask hostile internal state
//!   (`loaded_rounds`, `reserve_rounds`, `heat`).

mod burst;
mod crew;
mod fire;
mod group_move;
pub(crate) mod lay;
mod orders;
#[cfg(test)]
mod orders_tests;
mod shell;
mod shield;
mod snapshot;
mod spec;
mod targeting;
pub(crate) mod validation;
mod zone;

#[cfg(test)]
mod gun_laying_tests;
#[cfg(test)]
mod shield_tests;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod team_tests;
#[cfg(test)]
mod tests;

pub(crate) use crew::{ASSIGNED_RECRUIT_RADIUS_M, OPPORTUNISTIC_RECRUIT_RADIUS_M};
pub(crate) use orders::Receivers;
pub(crate) use shield::Plate;
pub(crate) use spec::{emplaced_weapon_definitions, mount_spec, MountSpec};

use crate::{aim::FireContext, perception::Sighting, terrain::Terrain, types::*, unit::Unit};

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
    pub destroyed: bool,
    pub id: u32,
    pub spec: &'static MountSpec,
    pub position: Point,
    pub facing_rad: f64,
    pub state: MountState,
    pub faction: Option<u32>,
    pub assigned_group: Option<u32>,
    pub original_assigned_group: Option<u32>,
    pub gunner: Option<usize>,
    /// The gunner has let go of a gun he cannot use, to fight with his own weapon (ADR 0034).
    pub gunner_let_go: bool,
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
    /// Its squad was ordered to fall back without it, and has had no other order since.
    pub left_by_order: bool,
    pub orient_order: Option<f64>,
    pub locked_facing: bool,
    pub beaten_zone_order: Option<(Point, f64)>,
    pub zone_watch: zone::ZoneWatch,
    /// Lay, ranging error, and ranged-in facings (ADR 0026 §4, §4a).
    pub lay: lay::GunLay,
    /// The burst being fired over these ticks, if any (ADR 0029).
    pub burst: Option<burst::Burst>,
    /// Cadence clock reading (`tick × cyclic_rpm`) at which the next round may fire (ADR 0029).
    pub next_round: u64,
}

impl MountRuntime {
    /// True while the gun is ordered somewhere it must be packed up and dragged to.
    fn must_relocate(&self) -> bool {
        self.relocate_order
            .is_some_and(|(dest, _)| self.position.distance(dest) > crew::RELOCATE_ARRIVAL_M)
    }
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
    pub(crate) fn damage_at(&mut self, shot: &crate::artillery::Strike) {
        if shot.shell != Shell::He {
            return;
        }
        for m in &mut self.mounts {
            if m.position.distance(shot.at) > 3. || m.destroyed {
                continue;
            }
            m.destroyed = true;
            m.gunner = None;
            m.loader = None;
            m.crew.clear();
            m.burst = None;
            m.loaded_rounds = 0;
            m.reserve_rounds = 0;
            m.relocate_order = None;
            m.reloading_until_tick = None;
            m.clearing_until_tick = None;
        }
    }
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
                let facing = crew::normalize_angle(p.facing_rad);
                let ranged_in = p
                    .ranged_in
                    .unwrap_or(p.initial_state == MountStateKind::Emplaced);
                Some(MountRuntime {
                    destroyed: false,
                    id: p.id,
                    spec: sp,
                    position: p.position,
                    facing_rad: facing,
                    state,
                    faction: p.initial_faction.or_else(|| {
                        p.assigned_group
                            .and_then(|gid| scenario.group(gid).map(|g| g.faction))
                    }),
                    assigned_group: p.assigned_group,
                    original_assigned_group: p.assigned_group,
                    gunner: None,
                    gunner_let_go: false,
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
                    left_by_order: false,
                    orient_order: None,
                    locked_facing: false,
                    beaten_zone_order: None,
                    zone_watch: zone::ZoneWatch::default(),
                    lay: lay::GunLay::new(p.position, facing, ranged_in),
                    burst: None,
                    next_round: 0,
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
            && !m.gunner_let_go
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
            m.gunner_let_go = shell::fights_for_himself(m, units, tick);
        }
        self.refresh_gun_sights(units);
        self.refresh_dragging(units);
        shield::refresh(&self.mounts, units);
        group_move::pace_squads(
            &self.mounts,
            units,
            &self.unit_crewing,
            &mut self.unit_speed_mult,
        );
    }

    /// Marks each seated gunner of an unpacked mount with his gun's sight height, which the
    /// posture system fits his body to (ADR 0027 Phase 2), and clears last tick's gun state that
    /// the fire pass publishes for his ducking (Phase 3).
    fn refresh_gun_sights(&self, units: &mut [Unit]) {
        for u in units.iter_mut() {
            u.combat.gun_sight = None;
            u.combat.duck.gun_wants_up = false;
            u.combat.duck.gun_busy_until = 0;
            u.combat.duck.gun_holding_fire = false;
        }
        for m in &self.mounts {
            let Some(g) = m.gunner else {
                continue;
            };
            if self.is_active_gunner(g, units) {
                units[g].combat.gun_sight = Some(m.spec.sight_height());
            }
        }
    }

    /// Tells the crew of each packed gun who drags it and how he moves, so that they rush and drop
    /// with him instead of each to his own beat (ADR 0022 §7).
    fn refresh_dragging(&self, units: &mut [Unit]) {
        for u in units.iter_mut() {
            u.combat.drags_with = None;
        }
        for m in &self.mounts {
            let Some(g) = m
                .gunner
                .filter(|_| m.state.kind() == MountStateKind::Packed)
            else {
                continue;
            };
            let Some(approach) = units[g].morale.as_ref().map(|s| s.approach) else {
                continue;
            };
            let with = Some((units[g].placement.id, approach));
            for &i in &m.crew {
                units[i].combat.drags_with = with;
            }
        }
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

    /// True when any heavy MG assigned to `subtree` is captured, has lost its gunner, or is jammed
    /// without a trained (`HeavyMg`) gunner able to clear it (ADR 0024 §3 `HeavyMgJammedOrLost`).
    /// A gun that has never been crewed yet (e.g. at battle start) is not lost.
    pub(crate) fn group_mg_jammed_or_lost(
        &self,
        group_faction: u32,
        subtree: &std::collections::BTreeSet<u32>,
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
            let lost_control = m.destroyed
                || m.faction != Some(group_faction)
                || (m.ever_crewed && m.gunner.is_none());
            let jammed_unclearable = m.jammed
                && !m
                    .gunner
                    .is_some_and(|g| units[g].has_proficiency(m.spec.proficiency()));
            lost_control || jammed_unclearable
        })
    }

    /// Runs emplaced MG cooling, jams, reloads, and grazing bursts inside the combat stage.
    pub(crate) fn step_combat(
        &mut self,
        ctx: &mut FireContext<'_>,
        observations: &[Vec<Sighting>],
        compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
    ) {
        if !self.enabled {
            return;
        }
        fire::step_combat(&mut self.mounts, ctx, observations, compliance_out);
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
