//! Order dispatch & delivery helpers for `OrderSystem` (ADR 0021 §6, ADR 0024 §1–§2).
//!
//! Splits physical voice/whistle/messenger dispatch, experience friction/overload calculation,
//! and delivery application out of `orders/mod.rs` to keep every submodule under 400 lines (F7).

use super::{
    compliance::report_deliver_tick,
    friendly_scene::FriendlyScene,
    hierarchy,
    queue::{self, OrderSubjects},
    recipients::{listed_group_leader, voice_recipients},
    transport, CommanderSelfState, InTransitOrder, OrderSystem, UnitOrderOverride,
};
use crate::{definitions::STEP, mounts::Receivers, terrain::Terrain, types::*, unit::Unit};

impl OrderSystem {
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

    pub(super) fn deliver_due(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        player_faction: u32,
        terrain: Terrain<'_>,
    ) {
        let tick = subj.tick;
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
                    let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
                    self.intel
                        .friendly
                        .order_sent(&item.order, group_id, &subtree, tick);
                    if hierarchy::combat_effective_group_leader(scenario, subj.units, group_id)
                        .is_none()
                    {
                        self.report_undelivered(
                            &item.order,
                            Some(group_id),
                            scenario,
                            subj,
                            terrain,
                        );
                    } else if let Some(plan) = item.order.plan {
                        self.install_group_plan(scenario, subj, group_id, plan);
                    } else {
                        self.apply_single_group_payload(
                            scenario,
                            subj,
                            player_faction,
                            group_id,
                            item.order.payload,
                        );
                    }
                }
                OrderTarget::NearbyVoice { .. } => {
                    let heard: Vec<usize> = item
                        .voice_recipients
                        .iter()
                        .filter_map(|uid| {
                            subj.units
                                .binary_search_by_key(uid, |u| u.placement.id)
                                .ok()
                        })
                        .filter(|&idx| subj.units[idx].is_combat_effective())
                        .collect();
                    if heard.is_empty() {
                        self.report_undelivered(&item.order, None, scenario, subj, terrain);
                    }
                    subj.mounts.apply_order(
                        Receivers::Hearers(&heard),
                        subj.units,
                        player_faction,
                        item.order.payload,
                    );
                    for idx in heard {
                        match item.order.payload {
                            OrderPayload::FireOnBeatenZone { center, radius } => {
                                subj.units[idx].combat.beaten_zone_order = Some((center, radius));
                            }
                            OrderPayload::SetFireDiscipline { discipline } => {
                                subj.units[idx].doctrine.fire_discipline = discipline;
                            }
                            OrderPayload::CancelOrder => {
                                subj.units[idx].combat.beaten_zone_order = None;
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
                        subj.units[idx].needs_decision = true;
                    }
                }
            }
        }
    }

    /// Tells the commander that `order` found nobody fit to take it, once the word can reach him:
    /// from where the squad's leader is, by voice or runner. A shout nobody answers is known at once.
    fn report_undelivered(
        &mut self,
        order: &CommandOrder,
        group_id: Option<u32>,
        scenario: &Scenario,
        subj: &OrderSubjects<'_>,
        terrain: Terrain<'_>,
    ) {
        let units = &*subj.units;
        let place = group_id
            .and_then(|g| listed_group_leader(scenario, units, g))
            .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
            .map(|i| &units[i]);
        let commander = self.active_commander_idx(units).map(|i| &units[i]);
        let arrives = report_deliver_tick(place, commander, terrain, subj.tick);
        self.intel
            .queue_undelivered_report(order.seq, group_id, place, commander, terrain, subj.tick);
        if let (Some(group), Some(cfg)) = (group_id, &self.config) {
            let groups = crate::groups::group_subtree_ids(&scenario.groups, group);
            let scene = FriendlyScene::of(scenario, subj, &self.group_orders, terrain);
            self.intel
                .friendly
                .found_nobody(scene, cfg.player_faction, &groups, arrives);
        }
    }

    pub(super) fn install_group_plan(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        group_id: u32,
        plan: OrderPlan,
    ) {
        let tick = subj.tick;
        let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
        let idx = self.ensure_group_entry(group_id, scenario, subj.units, tick);
        let entry = &mut self.group_orders[idx];
        entry.contingencies = plan.contingencies;
        entry.active_branch = None;
        entry.contingency_fired = false;
        entry.last_officer_contact_tick = tick;
        entry.start_main_plan();
        queue::install_steps(
            entry,
            plan.steps,
            scenario,
            &subtree,
            &mut self.unit_overrides,
            subj,
        );
    }

    fn apply_single_group_payload(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        player_faction: u32,
        group_id: u32,
        payload: OrderPayload,
    ) {
        let tick = subj.tick;
        let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
        if matches!(payload, OrderPayload::CancelOrder) {
            let mut dummy = queue::GroupPlanRuntime::new(group_id, scenario, subj.units, tick);
            queue::apply_payload_to_group(
                &mut dummy,
                &subtree,
                player_faction,
                payload,
                &mut self.unit_overrides,
                subj,
            );
            self.group_orders.retain(|g| !subtree.contains(&g.group_id));
            return;
        }
        let idx = self.ensure_group_entry(group_id, scenario, subj.units, tick);
        let entry = &mut self.group_orders[idx];
        entry.last_officer_contact_tick = tick;
        if matches!(
            payload,
            OrderPayload::MoveAdvance { .. }
                | OrderPayload::Hold { .. }
                | OrderPayload::AssaultCharge { .. }
                | OrderPayload::FallBackRally { .. }
        ) {
            entry.steps = vec![OrderStep {
                payload,
                advance_when: StepCompletion::Immediate,
            }];
            entry.step_index = 0;
            entry.step_started_tick = tick;
            entry.contingencies.clear();
            entry.active_branch = None;
            entry.contingency_fired = false;
            entry.start_main_plan();
        }
        queue::apply_payload_to_group(
            entry,
            &subtree,
            player_faction,
            payload,
            &mut self.unit_overrides,
            subj,
        );
    }

    fn ensure_group_entry(
        &mut self,
        group_id: u32,
        scenario: &Scenario,
        units: &[Unit],
        tick: u32,
    ) -> usize {
        if let Some(pos) = self
            .group_orders
            .iter()
            .position(|g| g.group_id == group_id)
        {
            pos
        } else {
            self.group_orders.push(queue::GroupPlanRuntime::new(
                group_id, scenario, units, tick,
            ));
            self.group_orders.len() - 1
        }
    }
}
