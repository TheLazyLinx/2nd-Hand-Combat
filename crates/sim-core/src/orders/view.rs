//! Read-only `OrderSystem` queries: per-unit directive resolution and viewer-filtered Officer
//! Mode presentation snapshots (ADR 0021, ADR 0024). Mutating per-tick stages live in `plans.rs`.

use super::{
    compliance, experience, hierarchy, places, transport, CommanderSelfState, OrderDirective,
    OrderSystem,
};
use crate::{terrain::Terrain, types::*, unit::Unit};

impl OrderSystem {
    /// Returns the active `OrderDirective` for `unit_idx` (if any) to inject before `morale::gate`.
    /// The player's officer always has one: with no order to follow he stands by.
    pub(crate) fn directive(
        &self,
        unit_idx: usize,
        units: &[Unit],
        scenario: &Scenario,
        terrain: Terrain<'_>,
    ) -> Option<OrderDirective> {
        let given = self.given_directive(unit_idx, units, scenario, terrain);
        if given.is_some() || Some(units[unit_idx].placement.id) != self.active_commander_id {
            return given;
        }
        Some(self.stand_by(units[unit_idx].nav.position, 0))
    }

    /// The player's officer with nothing to carry out: he holds near his post, takes cover and
    /// defends himself (#316).
    fn stand_by(&self, position: Point, delivered_tick: u32) -> OrderDirective {
        OrderDirective {
            payload: OrderPayload::Hold { position: None },
            delivered_tick,
            is_commander_self: true,
            stands_by: true,
            is_group_leader: true,
            leader_in_voice: true,
            pinned_obeys: None,
            resolved_point: self.commander_post.or(Some(position)),
        }
    }

    /// Notes where the player's officer was when he was last left without an order; he takes cover
    /// no farther from there than a man told to hold.
    pub(super) fn note_commander_post(
        &mut self,
        scenario: &Scenario,
        units: &[Unit],
        terrain: Terrain<'_>,
    ) {
        let idx = self.active_commander_idx(units);
        let free = idx.filter(|&i| {
            self.given_directive(i, units, scenario, terrain)
                .is_none_or(|d| d.stands_by)
        });
        self.commander_post = free.map(|i| self.commander_post.unwrap_or(units[i].nav.position));
    }

    /// The order `unit_idx` has been given, by himself or with his squad.
    fn given_directive(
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
            let own = match self.commander_self {
                CommanderSelfState::None => None,
                CommanderSelfState::Move {
                    destination,
                    route,
                    delivered_tick,
                } => Some(OrderDirective {
                    payload: OrderPayload::CommanderMove { destination, route },
                    delivered_tick,
                    is_commander_self: true,
                    stands_by: false,
                    is_group_leader: true,
                    leader_in_voice: true,
                    pinned_obeys: None,
                    resolved_point: Some(destination),
                }),
                // Nobody left to follow but himself: he stands by as with no order (#335).
                CommanderSelfState::Follow {
                    delivered_tick,
                    target_point: None,
                    ..
                } => Some(self.stand_by(unit.nav.position, delivered_tick)),
                CommanderSelfState::Follow {
                    group_id,
                    distance_m,
                    delivered_tick,
                    target_point: Some(target_point),
                } => Some(OrderDirective {
                    payload: OrderPayload::CommanderFollow {
                        group_id,
                        distance_m,
                    },
                    delivered_tick,
                    is_commander_self: true,
                    stands_by: false,
                    is_group_leader: true,
                    leader_in_voice: true,
                    pinned_obeys: None,
                    resolved_point: Some(target_point),
                }),
                CommanderSelfState::Hold {
                    position,
                    delivered_tick,
                } => Some(OrderDirective {
                    payload: OrderPayload::Hold { position },
                    delivered_tick,
                    is_commander_self: true,
                    stands_by: false,
                    is_group_leader: true,
                    leader_in_voice: true,
                    pinned_obeys: None,
                    resolved_point: position,
                }),
            };
            // Without an order of his own he carries out what the squad he leads was ordered.
            if own.is_some() || self.commanders_squad(scenario, units).is_none() {
                return own;
            }
        }

        let mut group_match: Option<(u32, OrderPayload, u32)> = None;
        let mut cursor = unit.placement.group;
        let mut depth = 0usize;
        while let Some(gid) = cursor {
            if let Some(entry) = self.group_orders.iter().find(|g| g.group_id == gid) {
                if let Some(payload) = entry.maneuver {
                    let payload = places::for_squad(&entry.places, unit.placement.group, payload);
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
            stands_by: false,
            is_group_leader,
            leader_in_voice,
            pinned_obeys: self.pinned_verdict(unit_idx, delivered_tick, payload),
            resolved_point,
        })
    }

    /// The squad the commander leads in person, if any. An officer with squads under him leads none:
    /// he goes where the player sends him.
    pub(super) fn commanders_squad(&self, scenario: &Scenario, units: &[Unit]) -> Option<u32> {
        let id = self.active_commander_id?;
        let group = units[self.active_commander_idx(units)?].placement.group?;
        (hierarchy::combat_effective_own_leader(scenario, units, group) == Some(id)
            && !crate::groups::is_command_group(scenario, group))
        .then_some(group)
    }

    /// Presentation snapshot for Officer Mode HUD & map overlays, filtered by `viewer` so
    /// Commander POV receives distant contingency/disobedience events with physical report delay,
    /// and his squads' orders as he gave them or last saw or heard of them.
    pub(crate) fn snapshot_for_viewer(
        &self,
        viewer: &Viewer,
        scenario: &Scenario,
        units: &[Unit],
        tick: u32,
    ) -> Option<OfficerSnapshot> {
        let cfg = self.config.as_ref()?;
        let cap = experience::profile(self.commander_experience);
        let commander = self.active_commander_idx(units).map(|idx| &units[idx]);
        let effective_voice_range = commander.map_or(0.0, transport::commander_voice_range);
        let area = commander.map_or_else(Default::default, |c| c.combat.command_area);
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
        let recent_squad_nerve = if commander_pov {
            self.intel.delivered_squad_nerve().to_vec()
        } else {
            self.events.squad_nerve().to_vec()
        };
        let recent_compliance = if commander_pov {
            self.intel.delivered_compliance().to_vec()
        } else {
            self.events.compliance().to_vec()
        };
        let active_group_orders = match self.friendly_reports(viewer, units) {
            Some(known) => known.orders().cloned().collect(),
            None => self
                .group_orders
                .iter()
                .filter(|g| {
                    scenario
                        .group(g.group_id)
                        .is_some_and(|def| def.faction == cfg.player_faction)
                })
                .map(|g| g.to_snapshot(tick))
                .collect(),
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
            effective_whistle_range: effective_voice_range * transport::WHISTLE_RANGE_MULTIPLIER,
            command_stretch: area.stretch(effective_voice_range),
            command_axis: area.axis(),
            handover_until_tick: self.handover_disruption_until,
            last_handover: self.events.handovers().last().copied(),
            recent_handovers: self.events.handovers().to_vec(),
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
            active_group_orders,
            recent_contingencies,
            recent_compliance,
            recent_undelivered: self.intel.reported_undelivered().to_vec(),
            recent_squad_nerve,
        })
    }
}
