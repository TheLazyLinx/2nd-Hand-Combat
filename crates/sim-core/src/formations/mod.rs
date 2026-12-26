//! 1914 squad formations, deployment & wheeling inertia, low-initiative leader sync, and
//! synchronized volley fire (ADR 0018).
//!
//! Invariants:
//! - When no grouped unit uses a non-`Loose` formation, `Volley` discipline, or `Low` initiative
//!   (and no runtime formation order has been issued), `FormationSystem` stays disabled with zero
//!   per-tick cost and preserves the legacy reference fingerprints bit-for-bit.
//! - Headings, slots, and volley windows read only friendly unit state, patrol waypoints, and
//!   own `Seen`/`Reported` memories — never unseen enemy positions.
//! - Zero RNG is consumed by formation geometry or volley cadence.

mod close_order;
mod corridor;
mod escort;
mod halt;
mod lead;
mod post;
mod shakeout;
mod slots;
mod succession;
mod view;
mod volley;
mod volley_target;
mod word;

#[cfg(test)]
mod column_order_tests;
#[cfg(test)]
mod corridor_tests;
#[cfg(test)]
mod shakeout_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod volley_tests;

pub(crate) use slots::{local_offset, project_clear};
pub(crate) use volley::{
    FirePermission, LOW_INIT_COOLDOWN_MULTIPLIER, LOW_INIT_SELF_DEFENSE_RANGE_M,
};

use crate::{
    definitions::STEP, map, perception::Sighting, terrain::Terrain, types::*, unit::Unit,
    world::WorldView,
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
    /// The leader of a squad that holds may shift to cover nearby without it moving.
    pub leader_moving: bool,
}

#[derive(Clone, Debug)]
struct GroupFormationState {
    group_id: u32,
    faction: u32,
    parent_id: Option<u32>,
    /// A command group: its leader goes with one of its squads (`escort`).
    commands_squads: bool,
    designated_leader_idx: Option<usize>,
    /// Indices into `Battle::units`, sorted in ascending unit-ID order.
    members: Vec<usize>,
    active_formation: Formation,
    spacing_override: f64,
    heading: (f64, f64),
    heading_initialized: bool,
    reorg_until_tick: u32,
    last_leader_idx: Option<usize>,
    /// Patrol waypoint the squad is making for (`succession`).
    waypoint: Option<usize>,
    succession_until_tick: u32,
    /// The ground it holds, once halted (`post`).
    post: Option<post::Post>,
    auto_deployed: bool,
    volley: VolleyState,
    halt: halt::HaltState,
}

impl GroupFormationState {
    #[inline]
    fn combat_effective_leader(&self, units: &[Unit]) -> Option<usize> {
        let listed = self.designated_leader_idx;
        self.members
            .iter()
            .copied()
            .filter(|&idx| units[idx].is_combat_effective())
            .min_by_key(|&idx| crate::command::lead_order(&units[idx], Some(idx) == listed))
    }
}

pub(crate) struct FormationSystem {
    enabled: bool,
    groups: Vec<GroupFormationState>,
    unit_group_idx: Vec<Option<usize>>,
    unit_slots: Vec<Option<Point>>,
    /// Men the leader's word reaches (`word`).
    led: Vec<bool>,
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
                led: vec![false; unit_count],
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
                    commands_squads: crate::groups::is_command_group(scenario, g.id),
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
                    waypoint: None,
                    succession_until_tick: 0,
                    post: None,
                    auto_deployed: false,
                    volley: VolleyState::default(),
                    halt: halt::HaltState::default(),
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
            led: vec![false; unit_count],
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
            let dur =
                slots::reorg_seconds(g.active_formation, formation, g.members.len()) * inertia_mult;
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
        order_of: impl Fn(usize, &[Unit]) -> Option<OrderPayload>,
        tick: u32,
    ) {
        if !self.enabled {
            return;
        }
        self.unit_slots.fill(None);
        self.led.fill(false);
        self.unit_speed_mult.fill(1.0);

        for g in &mut self.groups {
            if g.members.is_empty() {
                continue;
            }
            close_order::mark(g, units);
            let leader_idx = g.combat_effective_leader(units);
            succession::update(g, units, leader_idx, tick);

            let Some(lidx) = leader_idx else {
                continue;
            };
            word::pass(g, units, lidx, &mut self.in_voice_scratch, &mut self.led);
            halt::update(g, units, lidx, tick);

            shakeout::on_contact(g, units, lidx, &pre_observations[lidx], tick);

            if g.active_formation == Formation::Loose {
                continue;
            }

            // Update group heading from leader goal > primary threat memory > patrol waypoint.
            if let Some(new_heading) = slots::compute_heading(
                &units[lidx],
                scenario,
                g.heading_initialized.then_some(g.heading),
            ) {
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
            let inertia = units[lidx].doctrine.deployment_inertia;
            let drag = if reorganizing { inertia.max(1.0) } else { 1.0 };
            let sp = slots::spec(g.active_formation);
            let (anchor, leader_in_line) = post::update(g, units, lidx, order_of(lidx, units));

            // Assign deterministic slots for all combat-effective men in the line, ordered by where
            // they stand so nobody crosses through the squad to reach his slot.
            self.order_scratch.clear();
            self.order_scratch.extend(
                g.members
                    .iter()
                    .filter(|&&idx| {
                        (leader_in_line || idx != lidx) && units[idx].is_combat_effective()
                    })
                    .map(|&idx| (0.0, idx)),
            );
            let follower_count = self.order_scratch.len();
            // A moving squad closes up into files inside a corridor too narrow for it.
            let half_width =
                slots::local_offset(g.active_formation, 0, follower_count, g.spacing_override)
                    .0
                    .abs();
            let corridor = units[lidx]
                .nav
                .goal
                .and_then(|_| corridor::detect(terrain, anchor, g.heading, half_width));
            let (order, position) = (&mut self.order_scratch, |i: usize| units[i].nav.position);
            match corridor {
                Some(c) => corridor::order_followers(c, g.heading, anchor, order, position),
                None => {
                    slots::order_followers(g.active_formation, g.heading, anchor, order, position)
                }
            }
            self.lags_scratch.clear();
            for (rank, &(_, idx)) in self.order_scratch.iter().enumerate() {
                let spacing = if units[idx].doctrine.formation_spacing > 0.0 {
                    units[idx].doctrine.formation_spacing
                } else {
                    g.spacing_override
                };
                let (lat, depth) = match corridor {
                    Some(c) => corridor::local_offset(c, rank, follower_count),
                    None => slots::local_offset(g.active_formation, rank, follower_count, spacing),
                };
                let raw = slots::world_slot(anchor, g.heading, lat, depth);
                let slot = slots::project_clear_toward(terrain, raw, anchor);
                let aim = match g.post {
                    None => lead::ahead(raw, &units[lidx]),
                    Some(_) => raw,
                };
                self.unit_slots[idx] = Some(slots::project_clear_toward(terrain, aim, anchor));
                let lag = units[idx].nav.position.distance(slot);
                self.lags_scratch.push(lag);
                let mut mult = slots::follower_catchup_factor(lag);
                if sp.road_speed_bonus != 1.0
                    && map::surface(terrain.map, units[idx].nav.position) == Surface::Road
                {
                    mult *= sp.road_speed_bonus;
                }
                self.unit_speed_mult[idx] = mult / drag;
            }

            let mut leader_mult = if units[lidx].en_route() {
                slots::leader_pace_factor(&mut self.lags_scratch)
            } else {
                1.0
            };
            if sp.road_speed_bonus != 1.0
                && map::surface(terrain.map, units[lidx].nav.position) == Surface::Road
            {
                leader_mult *= sp.road_speed_bonus;
            }
            if reorganizing {
                leader_mult = leader_mult.min(REORG_SPEED_FACTOR);
            }
            self.unit_speed_mult[lidx] = leader_mult;
        }
        self.place_officers(units, terrain);
    }

    /// Read-only formation & initiative guidance for `decisions::decide_with`. `ordered`: his squad
    /// is carrying out an order, so a man out of earshot keeps up with it (ADR 0018 §5).
    pub(crate) fn directive(
        &self,
        unit_idx: usize,
        units: &[Unit],
        ordered: bool,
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

        let hold_in_place = is_low_init && (succession_stalled || !(self.led[unit_idx] || ordered));
        let escorted = self.escorted_leader(unit_idx, units);
        let wait_on_leader = is_low_init && (!is_leader || escorted.is_some()) && !hold_in_place;
        let leader = escorted.or(leader_idx).map(|lidx| &units[lidx]);

        Some(FormationDirective {
            slot: self.unit_slots[unit_idx].filter(|_| in_formation),
            formation_over_cover: in_formation && u.doctrine.formation_over_cover,
            hold_in_place,
            wait_on_leader,
            leader_charging: leader
                .is_some_and(|l| matches!(l.combat.behavior, Behavior::Charging | Behavior::Melee)),
            leader_moving: leader.is_some_and(Unit::en_route)
                && (escorted.is_some() || g.post.is_none()),
        })
    }

    /// Evaluates per-group volley windows once per tick before `item_actions::select`.
    pub(crate) fn step_pre_combat(
        &mut self,
        world: WorldView<'_>,
        post_observations: &[Vec<Sighting>],
        rng: &mut u64,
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
            volley::step_group(
                g,
                world,
                post_observations,
                rng,
                &mut self.in_voice_scratch,
                &mut self.fire_permissions,
                compliance_out,
            );
        }
    }
}
