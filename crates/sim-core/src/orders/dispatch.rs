//! Order issue and dispatch for `OrderSystem` (ADR 0021 §6, ADR 0024 §1–§2): checks, physical voice, whistle and
//! messenger delays and experience friction/overload. Delivery is in `deliver.rs`.

use super::{
    hierarchy,
    recipients::{self, listed_group_leader, voice_recipients},
    transport, validation, CommanderSelfState, InTransitOrder, OrderSystem,
};
use crate::{definitions::STEP, terrain::Terrain, types::*, unit::Unit};

impl OrderSystem {
    /// Checks a live order exactly as `queue_order` would, without queuing it, and returns the
    /// issuing commander's unit ID. The browser shows this result while a plan is drafted.
    pub(crate) fn check_order(
        &self,
        input: &OrderInput,
        scenario: &Scenario,
        units: &[Unit],
    ) -> Result<u32, String> {
        let Some(cfg) = &self.config else {
            return Err("Live orders require Officer Mode.".into());
        };
        let Some(issuer_unit_id) = self
            .active_commander_idx(units)
            .filter(|&i| units[i].is_combat_effective())
            .map(|i| units[i].placement.id)
        else {
            return Err("No combat-effective commander remains to issue orders.".into());
        };
        if let OrderPayload::RequestFire { center } = input.payload {
            if !matches!(input.target, OrderTarget::CommanderSelf)
                || input.plan.is_some()
                || !(0.0..scenario.map.width as f64).contains(&center.x)
                || !(0.0..scenario.map.height as f64).contains(&center.y)
            {
                return Err("Select an on-map target for a direct commander request.".into());
            }
            if !scenario.map.battlefield.as_ref().is_some_and(|b| {
                b.batteries
                    .iter()
                    .any(|a| a.faction == cfg.player_faction && a.rounds > 0)
            }) {
                return Err("No battery with ammunition available.".into());
            }
            return Ok(issuer_unit_id);
        }
        validation::validate_order_input(
            input,
            scenario,
            cfg.player_faction,
            self.commander_experience,
            &|g| self.plan_steps_of(g),
        )?;
        if let Some(i) = self.active_commander_idx(units) {
            recipients::check(input.target, scenario, units, &units[i])?;
        }
        Ok(issuer_unit_id)
    }

    /// Validates and enqueues a live order at the current tick boundary (ADR 0021 §10, ADR 0024).
    pub(crate) fn queue_order(
        &mut self,
        input: OrderInput,
        scenario: &Scenario,
        tick: u32,
        units: &[Unit],
    ) -> Result<u32, String> {
        let issuer_unit_id = self.check_order(&input, scenario, units)?;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let payload = input
            .plan
            .as_ref()
            .and_then(|p| p.steps.first().map(|s| s.payload))
            .unwrap_or(input.payload);
        let order = CommandOrder {
            seq,
            issued_tick: tick,
            issuer_unit_id,
            target: input.target,
            payload,
            plan: input.plan,
        };
        self.order_log.push(order.clone());
        if !matches!(order.payload, OrderPayload::RequestFire { .. }) {
            self.queued.push(order);
        }
        Ok(seq)
    }

    pub(super) fn dispatch_queued(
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
        let disruption_lag = self.handover_disruption_until.saturating_sub(tick);
        let exp = self.commander_experience;
        let queued = std::mem::take(&mut self.queued);
        for order in queued {
            match order.target {
                OrderTarget::CommanderSelf => {
                    self.apply_commander_self(order.payload, terrain, tick);
                    units[cmd_idx].needs_decision = true;
                }
                OrderTarget::Group { group_id } => {
                    // With nobody left to take it, the order still goes to where the squad's
                    // leader is: the commander learns it failed only from the report.
                    let Some(leader_id) =
                        hierarchy::combat_effective_group_leader(scenario, units, group_id)
                            .or_else(|| listed_group_leader(scenario, units, group_id))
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
                        transport::compute_delivery_ticks_with_plan(
                            &units[cmd_idx],
                            &units[rec_idx],
                            Some(&order.payload),
                            order.plan.as_ref(),
                            terrain,
                        )
                    };
                    let active_after = if matches!(order.payload, OrderPayload::CancelOrder) {
                        0
                    } else {
                        let already = self
                            .group_orders
                            .iter()
                            .any(|g| g.group_id == group_id && !g.cancelled)
                            || self.in_transit.iter().any(|t| {
                                matches!(t.order.target, OrderTarget::Group { group_id: g } if g == group_id)
                            });
                        self.active_direct_groups(scenario) + u32::from(!already)
                    };
                    let delay = if base_ticks == 0 {
                        0
                    } else {
                        transport::apply_experience_delay(base_ticks, exp, active_after)
                    };
                    let deliver_tick = tick.saturating_add(delay).saturating_add(disruption_lag);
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
                    let recipients: Vec<u32> = voice_recipients(units, cmd, radius_m).collect();
                    let base = (transport::VOICE_ORDER_DELAY_SECONDS / STEP)
                        .round()
                        .max(1.0) as u32;
                    let delay = transport::apply_experience_delay(
                        base,
                        exp,
                        self.active_direct_groups(scenario),
                    );
                    let deliver_tick = tick.saturating_add(delay).saturating_add(disruption_lag);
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

    fn apply_commander_self(&mut self, payload: OrderPayload, terrain: Terrain<'_>, tick: u32) {
        match payload {
            OrderPayload::CommanderMove { destination, route } => {
                self.commander_self = CommanderSelfState::Move {
                    destination: crate::formations::project_clear(terrain, destination),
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
                    position: position.map(|p| crate::formations::project_clear(terrain, p)),
                    delivered_tick: tick,
                };
            }
            OrderPayload::CancelOrder => {
                self.commander_self = CommanderSelfState::None;
            }
            _ => {}
        }
    }
}
