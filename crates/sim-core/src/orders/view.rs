//! Read-only directive resolution, commander-follow tracking, and viewer-filtered Officer Mode
//! presentation snapshot helpers for `OrderSystem` (ADR 0021, ADR 0024).

use super::{
    compliance, contingency, experience, hierarchy,
    queue::{self, GroupPlanRuntime},
    transport, CommanderSelfState, OrderDirective, OrderSystem,
};
use crate::{
    definitions::STEP, formations::FormationSystem, mounts::MountSystem,
    objectives::ObjectiveSystem, terrain::Terrain, types::*, unit::Unit,
};

impl OrderSystem {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_group_plans(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        formations: &mut FormationSystem,
        mounts: &mut MountSystem,
        objectives: &ObjectiveSystem,
        tick: u32,
    ) {
        let officer_mode = self.enabled();
        let player_faction = self.config.as_ref().map(|c| c.player_faction);
        let cmd_idx = self.active_commander_idx(units);
        let mut fired_events: Vec<(u32, String)> = Vec::new();
        for plan in &mut self.group_orders {
            if plan.cancelled {
                continue;
            }
            let subtree = crate::fog::group_subtree_ids(&scenario.groups, plan.group_id);
            contingency::update_group_trackers(
                plan,
                scenario,
                units,
                &subtree,
                cmd_idx,
                officer_mode,
                tick,
            );
            if let Some(branch_idx) = contingency::evaluate_trigger(
                plan, scenario, units, &subtree, objectives, mounts, tick,
            ) {
                let branch = plan.contingencies[branch_idx].clone();
                plan.contingency_fired = true;
                plan.active_branch = Some(branch.label.clone());
                queue::install_steps(
                    plan,
                    branch.steps,
                    scenario,
                    &subtree,
                    units,
                    &mut self.unit_overrides,
                    formations,
                    mounts,
                    tick,
                );
                fired_events.push((plan.group_id, branch.label));
            } else {
                queue::step_progression(
                    plan,
                    scenario,
                    &subtree,
                    units,
                    &mut self.unit_overrides,
                    terrain,
                    formations,
                    mounts,
                    objectives,
                    tick,
                );
            }
        }
        self.group_orders.retain(|g| !g.cancelled);
        for (group_id, label) in fired_events {
            let ev = ContingencyEvent {
                tick,
                group_id,
                label,
            };
            self.events.push_contingency(ev.clone());
            if player_faction
                .is_some_and(|pf| scenario.group(group_id).is_some_and(|g| g.faction == pf))
            {
                let sender = hierarchy::combat_effective_group_leader(scenario, units, group_id)
                    .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
                    .map(|i| &units[i]);
                let cmd = cmd_idx.map(|i| &units[i]);
                self.intel
                    .queue_contingency_report(ev, sender, cmd, terrain, tick);
            }
        }
    }

    pub(super) fn wake_finished_hesitations(&self, units: &mut [Unit], tick: u32) {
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

    pub(super) fn update_commander_follow(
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
                crate::formations::project_clear(
                    terrain,
                    Point {
                        x: units[lidx].nav.position.x - heading.0 * distance_m,
                        y: units[lidx].nav.position.y - heading.1 * distance_m,
                    },
                )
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
        if !self.has_any_orders() {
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
                    leader_in_voice: true,
                    pinned_obeys: None,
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
                    leader_in_voice: true,
                    pinned_obeys: None,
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
                    leader_in_voice: true,
                    pinned_obeys: None,
                    resolved_point: position,
                }),
            };
        }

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
        let leader_in_voice =
            compliance::has_leader_in_voice(unit_idx, units, scenario, self.active_commander_id);
        Some(OrderDirective {
            payload,
            delivered_tick,
            is_commander_self: false,
            is_group_leader,
            leader_in_voice,
            pinned_obeys: self.pinned_verdict(unit_idx, delivered_tick, payload),
            resolved_point,
        })
    }

    /// Presentation snapshot for Officer Mode HUD & map overlays, filtered by `viewer` so
    /// Commander POV receives distant contingency/disobedience events with physical report delay.
    pub(crate) fn snapshot_for_viewer(
        &self,
        viewer: &Viewer,
        scenario: &Scenario,
        units: &[Unit],
    ) -> Option<OfficerSnapshot> {
        let cfg = self.config.as_ref()?;
        let cap = experience::profile(self.commander_experience);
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
        let commander_pov = matches!(viewer, Viewer::Commander { .. });
        let recent_contingencies = if commander_pov {
            self.intel.delivered_contingencies().to_vec()
        } else {
            self.events.contingencies().to_vec()
        };
        let recent_compliance = if commander_pov {
            self.intel.delivered_compliance().to_vec()
        } else {
            self.events.compliance().to_vec()
        };
        Some(OfficerSnapshot {
            player_faction: cfg.player_faction,
            active_commander_id: self.active_commander_id,
            allow_all_seeing_viewer: cfg.allow_all_seeing_viewer,
            commander_experience: self.commander_experience,
            direct_span: cap.direct_span,
            active_direct_groups: self.active_direct_groups(scenario),
            max_queue_steps: cap.max_queue_steps,
            max_contingencies: cap.max_contingencies,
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
                .filter(|g| {
                    scenario
                        .group(g.group_id)
                        .is_some_and(|def| def.faction == cfg.player_faction)
                })
                .map(GroupPlanRuntime::to_snapshot)
                .collect(),
            recent_contingencies,
            recent_compliance,
        })
    }
}
