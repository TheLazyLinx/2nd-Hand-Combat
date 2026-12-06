//! 1914 squad formations, deployment & wheeling inertia, low-initiative leader sync, and
//! synchronized volley fire (ADR 0018).
//!
//! Invariants:
//! - When no grouped unit uses a non-`Loose` formation, `Volley` discipline, or `Low` initiative
//!   (and no runtime formation order has been issued), `FormationSystem` stays disabled with zero
//!   per-tick cost and preserves Phase 21a reference fingerprints bit-for-bit.
//! - Headings, slots, and volley windows read only friendly unit state, patrol waypoints, and
//!   own `Seen`/`Reported` memories — never unseen enemy positions.
//! - Zero RNG is consumed by formation geometry or volley cadence.

mod slots;
mod volley;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod volley_tests;

pub(crate) use slots::project_clear;
pub(crate) use volley::{
    FirePermission, LOW_INIT_COOLDOWN_MULTIPLIER, LOW_INIT_SELF_DEFENSE_RANGE_M,
};

use crate::{
    definitions::STEP, map, perception::Sighting, spatial::SpatialGrid, terrain::Terrain, types::*,
    unit::Unit,
};
use std::collections::HashMap;
use volley::VolleyState;

// Provisional inertia & succession constants (ADR 0018 §5–§6).
pub(crate) const LEADER_SUCCESSION_STALL_SECONDS: f64 = 4.0;
pub(crate) const WHEEL_INERTIA_SECONDS: f64 = 3.5;
pub(crate) const REORG_SPEED_FACTOR: f64 = 0.40;
pub(crate) const FORMATION_OVER_COVER_RADIUS_M: f64 = 1.5;
pub(crate) const FORMATION_LOCAL_COVER_RADIUS_M: f64 = 8.0;
const WHEEL_COS_THRESHOLD: f64 = std::f64::consts::FRAC_1_SQRT_2; // cos(45°)

/// Read-only squad guidance handed to `decisions::decide_with` for one unit on this tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FormationDirective {
    pub slot: Option<Point>,
    pub formation_over_cover: bool,
    pub hold_in_place: bool,
    pub wait_on_leader: bool,
    pub leader_charging: bool,
    pub leader_moving: bool,
}

#[derive(Clone, Debug)]
struct GroupFormationState {
    group_id: u32,
    faction: u32,
    parent_id: Option<u32>,
    designated_leader_idx: Option<usize>,
    /// Indices into `Battle::units`, sorted in ascending unit-ID order.
    members: Vec<usize>,
    active_formation: Formation,
    spacing_override: f64,
    heading: (f64, f64),
    heading_initialized: bool,
    reorg_until_tick: u32,
    last_leader_idx: Option<usize>,
    succession_until_tick: u32,
    auto_deployed: bool,
    volley: VolleyState,
}

impl GroupFormationState {
    #[inline]
    fn combat_effective_leader(&self, units: &[Unit]) -> Option<usize> {
        if let Some(idx) = self.designated_leader_idx {
            if units[idx].is_combat_effective() {
                return Some(idx);
            }
        }
        self.members
            .iter()
            .copied()
            .find(|&idx| units[idx].is_combat_effective())
    }
}

pub(crate) struct FormationSystem {
    enabled: bool,
    groups: Vec<GroupFormationState>,
    unit_group_idx: Vec<Option<usize>>,
    unit_slots: Vec<Option<Point>>,
    unit_speed_mult: Vec<f64>,
    fire_permissions: Vec<FirePermission>,
    lags_scratch: Vec<f64>,
    in_voice_scratch: Vec<usize>,
    order_scratch: Vec<(f64, usize)>,
}

impl FormationSystem {
    /// Builds precomputed per-group formation state once at `Battle::new` (`units` sorted by ID).
    pub(crate) fn new(scenario: &Scenario, units: &[Unit]) -> Self {
        let unit_count = units.len();
        if scenario.groups.is_empty() {
            return Self {
                enabled: false,
                groups: Vec::new(),
                unit_group_idx: vec![None; unit_count],
                unit_slots: vec![None; unit_count],
                unit_speed_mult: vec![1.0; unit_count],
                fire_permissions: vec![FirePermission::Allow; unit_count],
                lags_scratch: Vec::new(),
                in_voice_scratch: Vec::new(),
                order_scratch: Vec::new(),
            };
        }

        let mut sorted_defs: Vec<&GroupDefinition> = scenario.groups.iter().collect();
        sorted_defs.sort_by_key(|g| g.id);

        let group_idx_by_id: HashMap<u32, usize> = sorted_defs
            .iter()
            .enumerate()
            .map(|(idx, g)| (g.id, idx))
            .collect();
        let unit_idx_by_id: HashMap<u32, usize> = units
            .iter()
            .enumerate()
            .map(|(idx, u)| (u.placement.id, idx))
            .collect();

        let mut groups: Vec<GroupFormationState> = sorted_defs
            .iter()
            .map(|g| {
                let (resolved, _) = crate::groups::resolve_group_doctrine(scenario, g.id);
                let init_heading = match scenario
                    .faction(g.faction)
                    .map(|f| f.patrol_direction)
                    .unwrap_or_default()
                {
                    PatrolDirection::Forward => (1.0, 0.0),
                    PatrolDirection::Reverse => (-1.0, 0.0),
                };
                GroupFormationState {
                    group_id: g.id,
                    faction: g.faction,
                    parent_id: g.parent,
                    designated_leader_idx: g
                        .leader
                        .and_then(|uid| unit_idx_by_id.get(&uid).copied()),
                    members: Vec::new(),
                    active_formation: resolved.formation,
                    spacing_override: resolved.formation_spacing,
                    heading: init_heading,
                    heading_initialized: false,
                    reorg_until_tick: 0,
                    last_leader_idx: None,
                    succession_until_tick: 0,
                    auto_deployed: false,
                    volley: VolleyState::default(),
                }
            })
            .collect();

        let mut unit_group_idx = vec![None; unit_count];
        for (unit_idx, unit) in units.iter().enumerate() {
            if let Some(gid) = unit.placement.group {
                if let Some(&gidx) = group_idx_by_id.get(&gid) {
                    groups[gidx].members.push(unit_idx);
                    unit_group_idx[unit_idx] = Some(gidx);
                }
            }
        }
        for g in &mut groups {
            g.last_leader_idx = g.combat_effective_leader(units);
        }

        let enabled = units.iter().any(|u| {
            u.placement.group.is_some()
                && (u.doctrine.formation != Formation::Loose
                    || u.doctrine.fire_discipline != FireDiscipline::AtWill
                    || u.doctrine.initiative != Initiative::High)
        });

        Self {
            enabled,
            groups,
            unit_group_idx,
            unit_slots: vec![None; unit_count],
            unit_speed_mult: vec![1.0; unit_count],
            fire_permissions: vec![FirePermission::Allow; unit_count],
            lags_scratch: Vec::new(),
            in_voice_scratch: Vec::new(),
            order_scratch: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Returns slice of per-unit movement speed multipliers (empty when disabled = legacy `1.0`).
    #[inline]
    pub(crate) fn speed_multipliers(&self) -> &[f64] {
        if self.enabled {
            &self.unit_speed_mult
        } else {
            &[]
        }
    }

    /// Returns slice of per-unit volley fire permissions (empty when disabled = `Allow`).
    #[inline]
    pub(crate) fn fire_permissions(&self) -> &[FirePermission] {
        if self.enabled {
            &self.fire_permissions
        } else {
            &[]
        }
    }

    /// Returns the unit-length heading vector of `group_id` if present.
    pub(crate) fn group_heading(&self, group_id: u32) -> Option<(f64, f64)> {
        self.groups
            .iter()
            .find(|g| g.group_id == group_id)
            .map(|g| g.heading)
    }

    /// True when `group_id` is currently paying deployment/wheeling reorganization inertia.
    pub(crate) fn is_reorganizing(&self, group_id: u32, tick: u32) -> bool {
        self.groups
            .iter()
            .find(|g| g.group_id == group_id)
            .is_some_and(|g| tick < g.reorg_until_tick)
    }

    /// Updates fire discipline (`AtWill` / `Volley`) for direct members of `group_id` (ADR 0021).
    pub(crate) fn set_group_fire_discipline(
        &mut self,
        group_id: u32,
        discipline: FireDiscipline,
        units: &mut [Unit],
    ) -> bool {
        let Some(g) = self.groups.iter_mut().find(|g| g.group_id == group_id) else {
            return false;
        };
        if discipline == FireDiscipline::Volley {
            self.enabled = true;
        }
        for &idx in &g.members {
            units[idx].doctrine.fire_discipline = discipline;
        }
        true
    }

    /// Explicitly changes a group's active formation, incurring deployment inertia (ADR 0018 §6).
    /// Returns `true` when the group existed; wakes direct members to re-evaluate positions.
    pub(crate) fn set_group_formation(
        &mut self,
        group_id: u32,
        formation: Formation,
        units: &mut [Unit],
        tick: u32,
    ) -> bool {
        let Some(g) = self.groups.iter_mut().find(|g| g.group_id == group_id) else {
            return false;
        };
        self.enabled = true;
        g.auto_deployed = true;
        if g.active_formation != formation {
            let inertia_mult = g
                .combat_effective_leader(units)
                .map_or(1.0, |lidx| units[lidx].doctrine.deployment_inertia);
            let dur = slots::reorg_base_seconds(g.active_formation, formation) * inertia_mult;
            g.active_formation = formation;
            if dur > 0.0 {
                let ticks = (dur / STEP).round() as u32;
                g.reorg_until_tick = g.reorg_until_tick.max(tick.saturating_add(ticks));
            } else {
                g.reorg_until_tick = 0;
            }
            for &idx in &g.members {
                units[idx].needs_decision = true;
            }
        }
        true
    }

    /// Updates leaders, succession stalls, auto-deployment, headings, slots, and pacing before
    /// the decision stage.
    pub(crate) fn step_pre_decisions(
        &mut self,
        units: &mut [Unit],
        scenario: &Scenario,
        terrain: Terrain<'_>,
        pre_observations: &[Vec<Sighting>],
        tick: u32,
    ) {
        if !self.enabled {
            return;
        }
        self.unit_slots.fill(None);
        self.unit_speed_mult.fill(1.0);

        for g in &mut self.groups {
            if g.members.is_empty() {
                continue;
            }
            let leader_idx = g.combat_effective_leader(units);
            if let Some(prev) = g.last_leader_idx {
                if leader_idx != Some(prev) {
                    let stall = (LEADER_SUCCESSION_STALL_SECONDS / STEP).round() as u32;
                    g.succession_until_tick = tick.saturating_add(stall);
                    for &idx in &g.members {
                        units[idx].needs_decision = true;
                    }
                }
            }
            g.last_leader_idx = leader_idx;

            let Some(lidx) = leader_idx else {
                continue;
            };

            // One-shot autonomous `Column -> SkirmishLine` deployment on direct contact (ADR 0018).
            if g.active_formation == Formation::Column
                && !g.auto_deployed
                && units[lidx].doctrine.mission == Mission::Patrol
                && pre_observations[lidx].first().is_some_and(|s| {
                    units[lidx].nav.position.distance(s.position)
                        <= units[lidx].effective_engagement_distance()
                })
            {
                let inertia = units[lidx].doctrine.deployment_inertia;
                let dur =
                    slots::reorg_base_seconds(Formation::Column, Formation::SkirmishLine) * inertia;
                g.active_formation = Formation::SkirmishLine;
                g.auto_deployed = true;
                if dur > 0.0 {
                    let ticks = (dur / STEP).round() as u32;
                    g.reorg_until_tick = g.reorg_until_tick.max(tick.saturating_add(ticks));
                }
                for &idx in &g.members {
                    units[idx].needs_decision = true;
                }
            }

            if g.active_formation == Formation::Loose {
                continue;
            }

            // Update group heading from leader goal > primary threat memory > patrol waypoint.
            if let Some(new_heading) = slots::compute_heading(&units[lidx], scenario) {
                if g.heading_initialized && tick >= g.reorg_until_tick {
                    let dot = g.heading.0 * new_heading.0 + g.heading.1 * new_heading.1;
                    if dot < WHEEL_COS_THRESHOLD
                        && matches!(g.active_formation, Formation::Line | Formation::Column)
                    {
                        let dur = WHEEL_INERTIA_SECONDS * units[lidx].doctrine.deployment_inertia;
                        if dur > 0.0 {
                            g.reorg_until_tick = tick.saturating_add((dur / STEP).round() as u32);
                        }
                    }
                }
                g.heading = new_heading;
                g.heading_initialized = true;
            }

            let reorganizing = tick < g.reorg_until_tick;
            let sp = slots::spec(g.active_formation);
            let leader_pos = units[lidx].nav.position;

            // Assign deterministic slots for all combat-effective followers. For single-rank
            // `Line`/`SkirmishLine`, order followers by current lateral projection along the
            // heading's right axis (ties by unit ID) so squads facing west or wheeling 180° never
            // cross through one another to swap flanks.
            self.order_scratch.clear();
            let (rx, ry) = (-g.heading.1, g.heading.0);
            let sort_lateral = matches!(
                g.active_formation,
                Formation::Line | Formation::SkirmishLine
            );
            for &idx in &g.members {
                if idx == lidx || !units[idx].is_combat_effective() {
                    continue;
                }
                let lat_proj = if sort_lateral {
                    let p = units[idx].nav.position;
                    (p.x - leader_pos.x) * rx + (p.y - leader_pos.y) * ry
                } else {
                    0.0
                };
                self.order_scratch.push((lat_proj, idx));
            }
            if sort_lateral {
                self.order_scratch
                    .sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            }
            let follower_count = self.order_scratch.len();
            self.lags_scratch.clear();
            for (rank, &(_, idx)) in self.order_scratch.iter().enumerate() {
                let spacing = if units[idx].doctrine.formation_spacing > 0.0 {
                    units[idx].doctrine.formation_spacing
                } else {
                    g.spacing_override
                };
                let (lat, depth) =
                    slots::local_offset(g.active_formation, rank, follower_count, spacing);
                let raw = slots::world_slot(leader_pos, g.heading, lat, depth);
                let slot = slots::project_clear_toward(terrain, raw, leader_pos);
                self.unit_slots[idx] = Some(slot);
                let lag = units[idx].nav.position.distance(slot);
                self.lags_scratch.push(lag);
                let mut mult = slots::follower_catchup_factor(lag);
                if sp.road_speed_bonus != 1.0
                    && map::surface(terrain.map, units[idx].nav.position) == Surface::Road
                {
                    mult *= sp.road_speed_bonus;
                }
                self.unit_speed_mult[idx] = mult;
            }

            let mut leader_mult = if units[lidx].nav.goal.is_some() {
                slots::leader_pace_factor(&mut self.lags_scratch)
            } else {
                1.0
            };
            if sp.road_speed_bonus != 1.0 && map::surface(terrain.map, leader_pos) == Surface::Road
            {
                leader_mult *= sp.road_speed_bonus;
            }
            if reorganizing {
                leader_mult = leader_mult.min(REORG_SPEED_FACTOR);
            }
            self.unit_speed_mult[lidx] = leader_mult;
        }
    }

    /// Read-only formation & initiative guidance for `decisions::decide_with`.
    pub(crate) fn directive(
        &self,
        unit_idx: usize,
        units: &[Unit],
        tick: u32,
    ) -> Option<FormationDirective> {
        if !self.enabled {
            return None;
        }
        let gidx = self.unit_group_idx.get(unit_idx).copied().flatten()?;
        let g = &self.groups[gidx];
        let u = &units[unit_idx];
        let is_low_init = u.doctrine.initiative == Initiative::Low;
        let in_formation = g.active_formation != Formation::Loose;
        if !is_low_init && !in_formation {
            return None;
        }
        let leader_idx = g.combat_effective_leader(units);
        let is_leader = leader_idx == Some(unit_idx);
        let succession_stalled = tick < g.succession_until_tick;

        let leader_in_voice = leader_idx.is_some_and(|lidx| {
            if lidx == unit_idx {
                return true;
            }
            let l = &units[lidx];
            let voice = crate::morale::noise::effective_voice_range(u, l);
            u.nav.position.distance(l.nav.position) <= voice + 1e-9
        });

        let hold_in_place = is_low_init && (succession_stalled || !leader_in_voice);
        let wait_on_leader = is_low_init && !is_leader && !hold_in_place;
        let (leader_charging, leader_moving) = leader_idx.map_or((false, false), |lidx| {
            let l = &units[lidx];
            (
                matches!(l.combat.behavior, Behavior::Charging | Behavior::Melee),
                l.nav.goal.is_some(),
            )
        });

        Some(FormationDirective {
            slot: if in_formation && !is_leader {
                self.unit_slots[unit_idx]
            } else {
                None
            },
            formation_over_cover: in_formation && u.doctrine.formation_over_cover,
            hold_in_place,
            wait_on_leader,
            leader_charging,
            leader_moving,
        })
    }

    /// Evaluates per-group volley windows once per tick before `item_actions::select`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_pre_combat(
        &mut self,
        units: &[Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        post_observations: &[Vec<Sighting>],
        rng: &mut u64,
        tick: u32,
        compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
    ) {
        if !self.enabled {
            return;
        }
        self.fire_permissions.fill(FirePermission::Allow);
        for g in &mut self.groups {
            if g.members.is_empty() {
                continue;
            }
            let leader_idx = g.combat_effective_leader(units);
            let reorganizing = tick < g.reorg_until_tick;
            volley::step_group(
                &g.members,
                leader_idx,
                reorganizing,
                &mut g.volley,
                units,
                spatial,
                terrain,
                post_observations,
                rng,
                tick,
                &mut self.in_voice_scratch,
                &mut self.fire_permissions,
                compliance_out,
            );
        }
    }

    /// Presentation-only group cues filtered for `viewer` (never leaks enemy formations under fog).
    pub(crate) fn group_snapshots_for_viewer(
        &self,
        viewer: &Viewer,
        units: &[Unit],
        tick: u32,
    ) -> Vec<GroupSnapshot> {
        if self.groups.is_empty() {
            return Vec::new();
        }
        let allowed = slots::allowed_group_ids(
            viewer,
            self.groups.iter().map(|g| (g.group_id, g.parent_id)),
        );
        self.groups
            .iter()
            .filter(|g| match viewer {
                Viewer::AllSeeing => true,
                Viewer::Faction { faction_id } => g.faction == *faction_id,
                Viewer::Group { .. } => allowed.as_ref().is_some_and(|s| s.contains(&g.group_id)),
                Viewer::Commander { unit_id } => units
                    .binary_search_by_key(unit_id, |u| u.placement.id)
                    .ok()
                    .is_some_and(|idx| units[idx].placement.faction == g.faction),
            })
            .map(|g| GroupSnapshot {
                group_id: g.group_id,
                formation: g.active_formation,
                heading_rad: g.heading.1.atan2(g.heading.0),
                leader_id: g
                    .combat_effective_leader(units)
                    .map(|idx| units[idx].placement.id),
                reorganizing: tick < g.reorg_until_tick,
                volley_active: g.volley.is_active(tick),
            })
            .collect()
    }
}
