//! Officer Mode v1 command system: physical commander movement, squad-level live orders,
//! physical delivery delay, deterministic order log, delayed Commander POV reports, and automatic
//! 2IC handover (ADR 0021 Part B).
//!
//! Invariants:
//! - When `scenario.officer_mode` is `None` (Vanilla Doctrine Skirmish), `OrderSystem` stays
//!   disabled with zero per-tick cost and zero RNG.
//! - Live orders are stamped with `issued_tick` and applied strictly at tick boundaries so
//!   `(scenario, seed, order_log)` reproduces identical outcomes bit-for-bit (Decision E12).
//! - Delivered orders feed into `decisions::decide_with` BEFORE `morale::gate` so morale and
//!   suppression govern compliance organically.

mod directive;
mod hierarchy;
mod intel;
mod transport;

#[cfg(test)]
mod tests;

pub(crate) use directive::{propose as propose_order_decision, OrderDirective};
pub(crate) use hierarchy::validate_officer_mode;
pub(crate) use intel::CommanderIntel;

use crate::{
    definitions::STEP, formations::FormationSystem, morale::noise, objectives::ObjectiveSystem,
    perception::Sighting, terrain::Terrain, types::*, unit::Unit,
};

#[derive(Clone, Copy, Debug)]
enum CommanderSelfState {
    None,
    Move {
        destination: Point,
        route: Option<RoutePreference>,
        delivered_tick: u32,
    },
    Follow {
        group_id: u32,
        distance_m: f64,
        delivered_tick: u32,
        target_point: Option<Point>,
    },
    Hold {
        position: Option<Point>,
        delivered_tick: u32,
    },
}

#[derive(Clone, Debug)]
struct InTransitOrder {
    order: CommandOrder,
    deliver_tick: u32,
    transport: OrderTransport,
    origin: Point,
    destination: Point,
    voice_recipients: Vec<u32>,
}

#[derive(Clone, Debug)]
struct ActiveGroupOrder {
    group_id: u32,
    maneuver: Option<OrderPayload>,
    beaten_zone: Option<(Point, f64)>,
    delivered_tick: u32,
}

#[derive(Clone, Copy, Debug)]
struct UnitOrderOverride {
    payload: OrderPayload,
    delivered_tick: u32,
}

pub(crate) struct OrderSystem {
    config: Option<OfficerModeConfig>,
    active_commander_id: Option<u32>,
    handover_disruption_until: u32,
    last_handover: Option<HandoverEvent>,
    next_seq: u32,
    order_log: Vec<CommandOrder>,
    queued: Vec<CommandOrder>,
    in_transit: Vec<InTransitOrder>,
    commander_self: CommanderSelfState,
    group_orders: Vec<ActiveGroupOrder>,
    unit_overrides: Vec<Option<UnitOrderOverride>>,
    intel: CommanderIntel,
}

impl OrderSystem {
    pub(crate) fn new(scenario: &Scenario, units: &[Unit]) -> Self {
        let Some(cfg) = scenario.officer_mode.clone() else {
            return Self {
                config: None,
                active_commander_id: None,
                handover_disruption_until: 0,
                last_handover: None,
                next_seq: 1,
                order_log: Vec::new(),
                queued: Vec::new(),
                in_transit: Vec::new(),
                commander_self: CommanderSelfState::None,
                group_orders: Vec::new(),
                unit_overrides: Vec::new(),
                intel: CommanderIntel::default(),
            };
        };
        let active_commander_id = hierarchy::pick_initial_commander(scenario, units, &cfg);
        let intel = CommanderIntel::new(scenario, units, cfg.player_faction);
        Self {
            config: Some(cfg),
            active_commander_id,
            handover_disruption_until: 0,
            last_handover: None,
            next_seq: 1,
            order_log: Vec::new(),
            queued: Vec::new(),
            in_transit: Vec::new(),
            commander_self: CommanderSelfState::None,
            group_orders: Vec::new(),
            unit_overrides: vec![None; units.len()],
            intel,
        }
    }

    #[inline]
    pub(crate) fn enabled(&self) -> bool {
        self.config.is_some()
    }

    #[inline]
    pub(crate) fn config(&self) -> Option<&OfficerModeConfig> {
        self.config.as_ref()
    }

    #[inline]
    pub(crate) fn active_commander_id(&self) -> Option<u32> {
        self.active_commander_id
    }

    #[inline]
    pub(crate) fn order_log(&self) -> &[CommandOrder] {
        &self.order_log
    }

    #[inline]
    pub(crate) fn intel(&self) -> Option<&CommanderIntel> {
        self.enabled().then_some(&self.intel)
    }

    /// True when `unit_idx` has an active commander/squad/voice order and should not be held back
    /// by initial `stagger_first_decision` on early ticks.
    pub(crate) fn has_immediate_order(
        &self,
        unit_idx: usize,
        units: &[Unit],
        scenario: &Scenario,
    ) -> bool {
        if !self.enabled() {
            return false;
        }
        let u = &units[unit_idx];
        if Some(u.placement.id) == self.active_commander_id
            && !matches!(self.commander_self, CommanderSelfState::None)
        {
            return true;
        }
        if self
            .unit_overrides
            .get(unit_idx)
            .copied()
            .flatten()
            .is_some()
        {
            return true;
        }
        let mut cursor = u.placement.group;
        let mut depth = 0usize;
        while let Some(gid) = cursor {
            if self
                .group_orders
                .iter()
                .any(|g| g.group_id == gid && g.maneuver.is_some())
            {
                return true;
            }
            depth += 1;
            if depth > crate::groups::ENGINE_MAX_GROUP_DEPTH {
                break;
            }
            cursor = scenario.group(gid).and_then(|g| g.parent);
        }
        false
    }

    /// Validates and enqueues a live order at the current tick boundary (ADR 0021 §10).
    pub(crate) fn queue_order(
        &mut self,
        input: OrderInput,
        scenario: &Scenario,
        tick: u32,
    ) -> Result<u32, String> {
        let Some(cfg) = &self.config else {
            return Err("Live orders require Officer Mode.".into());
        };
        let Some(issuer_unit_id) = self.active_commander_id else {
            return Err("No combat-effective commander remains to issue orders.".into());
        };
        validate_order_input(&input, scenario, cfg.player_faction)?;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let order = CommandOrder {
            seq,
            issued_tick: tick,
            issuer_unit_id,
            target: input.target,
            payload: input.payload,
        };
        self.order_log.push(order);
        self.queued.push(order);
        Ok(seq)
    }

    /// Runs once per simulation tick before formations & decisions: handles 2IC handover,
    /// dispatches queued orders, delivers matured orders, updates commander follow position, and
    /// advances delayed Commander POV squad reports.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_pre_decisions(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        pre_observations: &[Vec<Sighting>],
        formations: &mut FormationSystem,
        objectives: &ObjectiveSystem,
        tick: u32,
    ) {
        let Some(player_faction) = self.config.as_ref().map(|c| c.player_faction) else {
            return;
        };
        self.check_handover(scenario, units, player_faction, tick);
        self.dispatch_queued(scenario, units, terrain, tick);
        self.deliver_due(scenario, units, formations, tick);
        self.wake_finished_hesitations(units, tick);
        self.update_commander_follow(scenario, units, terrain, formations);

        let cmd_idx = self.active_commander_idx(units);
        if let Some(cidx) = cmd_idx {
            objectives.record_commander_sight(
                &units[cidx],
                terrain,
                units,
                pre_observations.get(cidx),
                &mut self.intel,
            );
        }
        self.intel
            .step(scenario, units, cmd_idx, objectives, terrain, tick);
    }

    fn active_commander_idx(&self, units: &[Unit]) -> Option<usize> {
        let id = self.active_commander_id?;
        units.binary_search_by_key(&id, |u| u.placement.id).ok()
    }

    fn check_handover(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        player_faction: u32,
        tick: u32,
    ) {
        let Some(prev_id) = self.active_commander_id else {
            return;
        };
        let still_effective = units
            .binary_search_by_key(&prev_id, |u| u.placement.id)
            .ok()
            .is_some_and(|idx| units[idx].is_combat_effective());
        if still_effective {
            return;
        }
        let next = hierarchy::pick_handover_successor(scenario, units, player_faction, prev_id);
        self.commander_self = CommanderSelfState::None;
        self.active_commander_id = next;
        if let Some(new_id) = next {
            let lag = (transport::HANDOVER_DISRUPTION_SECONDS / STEP).round() as u32;
            let until = tick.saturating_add(lag);
            self.handover_disruption_until = self.handover_disruption_until.max(until);
            self.last_handover = Some(HandoverEvent {
                tick,
                previous_commander_id: prev_id,
                new_commander_id: new_id,
                disruption_until_tick: until,
            });
            if let Ok(idx) = units.binary_search_by_key(&new_id, |u| u.placement.id) {
                units[idx].needs_decision = true;
            }
        }
    }

    fn dispatch_queued(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        if self.queued.is_empty() {
            return;
        }
        let Some(cmd_idx) = self.active_commander_idx(units) else {
            self.queued.clear();
            return;
        };
        let Some(player_faction) = self.config.as_ref().map(|c| c.player_faction) else {
            self.queued.clear();
            return;
        };
        let disruption_lag = self.handover_disruption_until.saturating_sub(tick);
        let queued = std::mem::take(&mut self.queued);
        for order in queued {
            match order.target {
                OrderTarget::CommanderSelf => {
                    match order.payload {
                        OrderPayload::CommanderMove { destination, route } => {
                            let clear = crate::formations::project_clear(terrain, destination);
                            self.commander_self = CommanderSelfState::Move {
                                destination: clear,
                                route,
                                delivered_tick: tick,
                            };
                        }
                        OrderPayload::CommanderFollow {
                            group_id,
                            distance_m,
                        } => {
                            self.commander_self = CommanderSelfState::Follow {
                                group_id,
                                distance_m: distance_m.clamp(
                                    transport::MIN_FOLLOW_DISTANCE_M,
                                    transport::MAX_FOLLOW_DISTANCE_M,
                                ),
                                delivered_tick: tick,
                                target_point: None,
                            };
                        }
                        OrderPayload::Hold { position } => {
                            self.commander_self = CommanderSelfState::Hold {
                                position: position
                                    .map(|p| crate::formations::project_clear(terrain, p)),
                                delivered_tick: tick,
                            };
                        }
                        OrderPayload::CancelOrder => {
                            self.commander_self = CommanderSelfState::None;
                        }
                        _ => {}
                    }
                    units[cmd_idx].needs_decision = true;
                }
                OrderTarget::Group { group_id } => {
                    let Some(leader_id) =
                        hierarchy::combat_effective_group_leader(scenario, units, group_id)
                    else {
                        continue;
                    };
                    let Ok(rec_idx) = units.binary_search_by_key(&leader_id, |u| u.placement.id)
                    else {
                        continue;
                    };
                    let (base_ticks, transport_kind) = if rec_idx == cmd_idx {
                        (0, OrderTransport::SelfDirect)
                    } else {
                        transport::compute_delivery_ticks(
                            &units[cmd_idx],
                            &units[rec_idx],
                            Some(&order.payload),
                            terrain,
                        )
                    };
                    let deliver_tick = tick
                        .saturating_add(base_ticks)
                        .saturating_add(disruption_lag);
                    self.in_transit.push(InTransitOrder {
                        order,
                        deliver_tick,
                        transport: transport_kind,
                        origin: units[cmd_idx].nav.position,
                        destination: units[rec_idx].nav.position,
                        voice_recipients: Vec::new(),
                    });
                }
                OrderTarget::NearbyVoice { radius_m } => {
                    let cmd = &units[cmd_idx];
                    let recipients: Vec<u32> = units
                        .iter()
                        .filter(|u| {
                            u.placement.id != cmd.placement.id
                                && u.placement.faction == player_faction
                                && u.is_combat_effective()
                                && cmd.nav.position.distance(u.nav.position)
                                    <= noise::effective_voice_range(cmd, u).min(radius_m) + 1e-9
                        })
                        .map(|u| u.placement.id)
                        .collect();
                    if recipients.is_empty() {
                        continue;
                    }
                    let voice_ticks = (transport::VOICE_ORDER_DELAY_SECONDS / STEP)
                        .round()
                        .max(1.0) as u32;
                    let deliver_tick = tick
                        .saturating_add(voice_ticks)
                        .saturating_add(disruption_lag);
                    self.in_transit.push(InTransitOrder {
                        order,
                        deliver_tick,
                        transport: OrderTransport::Voice,
                        origin: cmd.nav.position,
                        destination: cmd.nav.position,
                        voice_recipients: recipients,
                    });
                }
            }
        }
    }

    fn deliver_due(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        formations: &mut FormationSystem,
        tick: u32,
    ) {
        if self.in_transit.is_empty() {
            return;
        }
        let mut due = Vec::new();
        let mut keep = Vec::with_capacity(self.in_transit.len());
        for item in self.in_transit.drain(..) {
            if item.deliver_tick <= tick {
                due.push(item);
            } else {
                keep.push(item);
            }
        }
        self.in_transit = keep;
        for item in due {
            match item.order.target {
                OrderTarget::CommanderSelf => {}
                OrderTarget::Group { group_id } => {
                    self.apply_group_order(
                        scenario,
                        units,
                        formations,
                        group_id,
                        item.order.payload,
                        tick,
                    );
                }
                OrderTarget::NearbyVoice { .. } => {
                    for uid in item.voice_recipients {
                        if let Ok(idx) = units.binary_search_by_key(&uid, |u| u.placement.id) {
                            if !units[idx].is_combat_effective() {
                                continue;
                            }
                            match item.order.payload {
                                OrderPayload::FireOnBeatenZone { center, radius } => {
                                    units[idx].combat.beaten_zone_order = Some((center, radius));
                                }
                                OrderPayload::SetFireDiscipline { discipline } => {
                                    units[idx].doctrine.fire_discipline = discipline;
                                }
                                OrderPayload::CancelOrder => {
                                    units[idx].combat.beaten_zone_order = None;
                                    self.unit_overrides[idx] = None;
                                }
                                OrderPayload::MoveAdvance { .. }
                                | OrderPayload::Hold { .. }
                                | OrderPayload::AssaultCharge { .. }
                                | OrderPayload::FallBackRally { .. } => {
                                    self.unit_overrides[idx] = Some(UnitOrderOverride {
                                        payload: item.order.payload,
                                        delivered_tick: tick,
                                    });
                                }
                                _ => {}
                            }
                            units[idx].needs_decision = true;
                        }
                    }
                }
            }
        }
    }

    fn apply_group_order(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        formations: &mut FormationSystem,
        group_id: u32,
        payload: OrderPayload,
        tick: u32,
    ) {
        let subtree = crate::fog::group_subtree_ids(&scenario.groups, group_id);
        let member_indices: Vec<usize> = units
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                u.placement.group.is_some_and(|gid| subtree.contains(&gid))
                    && u.is_combat_effective()
            })
            .map(|(idx, _)| idx)
            .collect();
        if member_indices.is_empty() {
            return;
        }
        match payload {
            OrderPayload::SetFormation { formation } => {
                for &gid in &subtree {
                    formations.set_group_formation(gid, formation, units, tick);
                }
            }
            OrderPayload::SetFireDiscipline { discipline } => {
                for &gid in &subtree {
                    formations.set_group_fire_discipline(gid, discipline, units);
                }
            }
            OrderPayload::FireOnBeatenZone { center, radius } => {
                for &idx in &member_indices {
                    units[idx].combat.beaten_zone_order = Some((center, radius));
                }
                let entry = self.group_order_entry(group_id, tick);
                entry.beaten_zone = Some((center, radius));
            }
            OrderPayload::CancelOrder => {
                for &idx in &member_indices {
                    units[idx].combat.beaten_zone_order = None;
                    units[idx].needs_decision = true;
                    if let Some(slot) = self.unit_overrides.get_mut(idx) {
                        *slot = None;
                    }
                }
                self.group_orders.retain(|g| !subtree.contains(&g.group_id));
            }
            OrderPayload::MoveAdvance { .. }
            | OrderPayload::Hold { .. }
            | OrderPayload::AssaultCharge { .. }
            | OrderPayload::FallBackRally { .. } => {
                let entry = self.group_order_entry(group_id, tick);
                entry.maneuver = Some(payload);
                entry.delivered_tick = tick;
                for &idx in &member_indices {
                    if let Some(slot) = self.unit_overrides.get_mut(idx) {
                        *slot = None;
                    }
                    units[idx].needs_decision = true;
                }
            }
            _ => {}
        }
    }

    fn group_order_entry(&mut self, group_id: u32, tick: u32) -> &mut ActiveGroupOrder {
        if let Some(pos) = self
            .group_orders
            .iter()
            .position(|g| g.group_id == group_id)
        {
            &mut self.group_orders[pos]
        } else {
            self.group_orders.push(ActiveGroupOrder {
                group_id,
                maneuver: None,
                beaten_zone: None,
                delivered_tick: tick,
            });
            self.group_orders.last_mut().expect("pushed entry")
        }
    }

    fn wake_finished_hesitations(&self, units: &mut [Unit], tick: u32) {
        let hesitation_ticks = (transport::SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32;
        for (idx, ov) in self.unit_overrides.iter().enumerate() {
            if let Some(o) = ov {
                if o.delivered_tick.saturating_add(hesitation_ticks) == tick {
                    units[idx].needs_decision = true;
                }
            }
        }
        for g in &self.group_orders {
            if g.maneuver.is_some() && g.delivered_tick.saturating_add(hesitation_ticks) == tick {
                for u in units.iter_mut() {
                    if u.placement.group == Some(g.group_id) && u.is_combat_effective() {
                        u.needs_decision = true;
                    }
                }
            }
        }
    }

    fn update_commander_follow(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        formations: &FormationSystem,
    ) {
        let CommanderSelfState::Follow {
            group_id,
            distance_m,
            target_point: prev_target,
            ..
        } = self.commander_self
        else {
            return;
        };
        let Some(cmd_idx) = self.active_commander_idx(units) else {
            return;
        };
        let next_pt = hierarchy::combat_effective_group_leader(scenario, units, group_id)
            .and_then(|leader_id| {
                units
                    .binary_search_by_key(&leader_id, |u| u.placement.id)
                    .ok()
            })
            .filter(|&lidx| lidx != cmd_idx)
            .map(|lidx| {
                let goal_heading = units[lidx].nav.goal.and_then(|g| {
                    let dx = g.x - units[lidx].nav.position.x;
                    let dy = g.y - units[lidx].nav.position.y;
                    let len = dx.hypot(dy);
                    (len > 1.0).then_some((dx / len, dy / len))
                });
                let heading = goal_heading
                    .or_else(|| formations.group_heading(group_id))
                    .unwrap_or_else(|| {
                        match scenario
                            .faction(units[lidx].placement.faction)
                            .map(|f| f.patrol_direction)
                            .unwrap_or_default()
                        {
                            PatrolDirection::Forward => (1.0, 0.0),
                            PatrolDirection::Reverse => (-1.0, 0.0),
                        }
                    });
                let raw = Point {
                    x: units[lidx].nav.position.x - heading.0 * distance_m,
                    y: units[lidx].nav.position.y - heading.1 * distance_m,
                };
                crate::formations::project_clear(terrain, raw)
            });
        if let CommanderSelfState::Follow {
            ref mut target_point,
            ..
        } = self.commander_self
        {
            *target_point = next_pt;
        }
        if let Some(pt) = next_pt {
            if prev_target.is_none_or(|prev| prev.distance(pt) > 0.75) {
                units[cmd_idx].needs_decision = true;
            }
        }
    }

    /// Returns the active `OrderDirective` for `unit_idx` (if any) to inject before `morale::gate`.
    pub(crate) fn directive(
        &self,
        unit_idx: usize,
        units: &[Unit],
        scenario: &Scenario,
        terrain: Terrain<'_>,
    ) -> Option<OrderDirective> {
        if !self.enabled() {
            return None;
        }
        let unit = &units[unit_idx];
        if Some(unit.placement.id) == self.active_commander_id {
            return match self.commander_self {
                CommanderSelfState::None => None,
                CommanderSelfState::Move {
                    destination,
                    route,
                    delivered_tick,
                } => Some(OrderDirective {
                    payload: OrderPayload::CommanderMove { destination, route },
                    delivered_tick,
                    is_commander_self: true,
                    is_group_leader: true,
                    resolved_point: Some(destination),
                }),
                CommanderSelfState::Follow {
                    group_id,
                    distance_m,
                    delivered_tick,
                    target_point,
                } => Some(OrderDirective {
                    payload: OrderPayload::CommanderFollow {
                        group_id,
                        distance_m,
                    },
                    delivered_tick,
                    is_commander_self: true,
                    is_group_leader: true,
                    resolved_point: target_point,
                }),
                CommanderSelfState::Hold {
                    position,
                    delivered_tick,
                } => Some(OrderDirective {
                    payload: OrderPayload::Hold { position },
                    delivered_tick,
                    is_commander_self: true,
                    is_group_leader: true,
                    resolved_point: position,
                }),
            };
        }

        // Check unit's direct group (or nearest ancestor group) for an active maneuver order.
        let mut group_match: Option<(u32, OrderPayload, u32)> = None;
        let mut cursor = unit.placement.group;
        let mut depth = 0usize;
        while let Some(gid) = cursor {
            if let Some(entry) = self.group_orders.iter().find(|g| g.group_id == gid) {
                if let Some(payload) = entry.maneuver {
                    group_match = Some((gid, payload, entry.delivered_tick));
                    break;
                }
            }
            depth += 1;
            if depth > crate::groups::ENGINE_MAX_GROUP_DEPTH {
                break;
            }
            cursor = scenario.group(gid).and_then(|g| g.parent);
        }

        let voice_ov = self.unit_overrides.get(unit_idx).copied().flatten();
        let chosen = match (voice_ov, group_match) {
            (Some(v), Some((_, _, gt))) if v.delivered_tick >= gt => {
                Some((v.payload, v.delivered_tick, true))
            }
            (Some(v), None) => Some((v.payload, v.delivered_tick, true)),
            (_, Some((_gid, gp, gt))) => {
                let is_leader = unit.placement.group.is_some_and(|direct_gid| {
                    hierarchy::combat_effective_group_leader(scenario, units, direct_gid)
                        == Some(unit.placement.id)
                });
                Some((gp, gt, is_leader))
            }
            (None, None) => None,
        };
        let (payload, delivered_tick, is_group_leader) = chosen?;
        let resolved_point = match payload {
            OrderPayload::MoveAdvance { destination, .. }
            | OrderPayload::FallBackRally { destination } => {
                Some(crate::formations::project_clear(terrain, destination))
            }
            OrderPayload::Hold { position } => {
                position.map(|p| crate::formations::project_clear(terrain, p))
            }
            OrderPayload::AssaultCharge { target_point } => {
                Some(crate::formations::project_clear(terrain, target_point))
            }
            _ => None,
        };
        Some(OrderDirective {
            payload,
            delivered_tick,
            is_commander_self: false,
            is_group_leader,
            resolved_point,
        })
    }

    /// Presentation snapshot for Officer Mode HUD & map overlays (ADR 0021 §12).
    pub(crate) fn snapshot(&self, units: &[Unit]) -> Option<OfficerSnapshot> {
        let cfg = self.config.as_ref()?;
        let (effective_voice_range, effective_whistle_range) =
            self.active_commander_idx(units).map_or((0.0, 0.0), |idx| {
                let vr = transport::commander_voice_range(&units[idx]);
                (vr, vr * transport::WHISTLE_RANGE_MULTIPLIER)
            });
        let (commander_move, follow_group_id, follow_distance_m) = match self.commander_self {
            CommanderSelfState::Move { destination, .. } => (Some(destination), None, None),
            CommanderSelfState::Follow {
                group_id,
                distance_m,
                ..
            } => (None, Some(group_id), Some(distance_m)),
            _ => (None, None, None),
        };
        Some(OfficerSnapshot {
            player_faction: cfg.player_faction,
            active_commander_id: self.active_commander_id,
            allow_all_seeing_viewer: cfg.allow_all_seeing_viewer,
            effective_voice_range,
            effective_whistle_range,
            handover_until_tick: self.handover_disruption_until,
            last_handover: self.last_handover,
            commander_move,
            follow_group_id,
            follow_distance_m,
            in_transit_orders: self
                .in_transit
                .iter()
                .map(|t| InTransitOrderSnapshot {
                    seq: t.order.seq,
                    target: t.order.target,
                    payload: t.order.payload,
                    issued_tick: t.order.issued_tick,
                    deliver_tick: t.deliver_tick,
                    transport: t.transport,
                    origin: t.origin,
                    destination: t.destination,
                })
                .collect(),
            active_group_orders: self
                .group_orders
                .iter()
                .map(|g| ActiveGroupOrderSnapshot {
                    group_id: g.group_id,
                    maneuver: g.maneuver,
                    beaten_zone: g.beaten_zone.map(|(p, _)| p),
                    beaten_zone_radius: g.beaten_zone.map(|(_, r)| r),
                    delivered_tick: g.delivered_tick,
                })
                .collect(),
        })
    }
}

fn validate_point(map: &ArenaMap, p: Point, label: &str) -> Result<(), String> {
    if !p.x.is_finite() || !p.y.is_finite() {
        return Err(format!("{label} coordinates must be finite."));
    }
    if p.x < 0.0 || p.y < 0.0 || p.x > map.width as f64 || p.y > map.height as f64 {
        return Err(format!("{label} must lie inside the map."));
    }
    Ok(())
}

fn validate_order_input(
    input: &OrderInput,
    scenario: &Scenario,
    player_faction: u32,
) -> Result<(), String> {
    match input.target {
        OrderTarget::CommanderSelf => match input.payload {
            OrderPayload::CommanderMove { destination, .. } => {
                validate_point(&scenario.map, destination, "Commander destination")?;
            }
            OrderPayload::CommanderFollow {
                group_id,
                distance_m,
            } => {
                if !distance_m.is_finite() || distance_m <= 0.0 {
                    return Err("Follow distance must be a positive finite number.".into());
                }
                let ok = scenario
                    .group(group_id)
                    .is_some_and(|g| g.faction == player_faction);
                if !ok {
                    return Err("CommanderFollow must target a friendly group.".into());
                }
            }
            OrderPayload::Hold { position } => {
                if let Some(p) = position {
                    validate_point(&scenario.map, p, "Hold position")?;
                }
            }
            OrderPayload::CancelOrder => {}
            _ => {
                return Err(
                    "CommanderSelf only accepts self-movement, Hold, or CancelOrder.".into(),
                )
            }
        },
        OrderTarget::Group { group_id } => {
            let ok = scenario
                .group(group_id)
                .is_some_and(|g| g.faction == player_faction);
            if !ok {
                return Err("Group order must target a friendly group.".into());
            }
            validate_squad_payload(&input.payload, &scenario.map)?;
        }
        OrderTarget::NearbyVoice { radius_m } => {
            if !radius_m.is_finite() || radius_m <= 0.0 {
                return Err("NearbyVoice radius must be a positive finite number.".into());
            }
            validate_squad_payload(&input.payload, &scenario.map)?;
        }
    }
    Ok(())
}

fn validate_squad_payload(payload: &OrderPayload, map: &ArenaMap) -> Result<(), String> {
    match *payload {
        OrderPayload::CommanderMove { .. } | OrderPayload::CommanderFollow { .. } => {
            Err("Self-movement payloads require OrderTarget::CommanderSelf.".into())
        }
        OrderPayload::MoveAdvance { destination, .. } => {
            validate_point(map, destination, "Move destination")
        }
        OrderPayload::Hold { position } => {
            if let Some(p) = position {
                validate_point(map, p, "Hold position")?;
            }
            Ok(())
        }
        OrderPayload::AssaultCharge { target_point } => {
            validate_point(map, target_point, "Assault target")
        }
        OrderPayload::FallBackRally { destination } => {
            validate_point(map, destination, "Rally destination")
        }
        OrderPayload::FireOnBeatenZone { center, radius } => {
            validate_point(map, center, "Beaten-zone centre")?;
            if !radius.is_finite() || radius <= 0.0 {
                return Err("Beaten-zone radius must be positive and finite.".into());
            }
            Ok(())
        }
        OrderPayload::SetFormation { .. }
        | OrderPayload::SetFireDiscipline { .. }
        | OrderPayload::CancelOrder => Ok(()),
    }
}
