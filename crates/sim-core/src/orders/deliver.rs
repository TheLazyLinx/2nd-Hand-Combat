//! Order delivery for `OrderSystem` (ADR 0021 §5–§6, ADR 0024 §2): hands orders whose journey has
//! ended to the squad or the men in earshot, and sends word back when nobody could take one.

use super::{
    compliance::report_deliver_tick,
    friendly_scene::FriendlyScene,
    hierarchy,
    overtaken::{self, AppliedOrder},
    queue::{self, OrderSubjects},
    recipients::listed_group_leader,
    CommanderSelfState, OrderSystem, UnitOrderOverride,
};
use crate::{mounts::Receivers, terrain::Terrain, types::*, unit::Unit};
use std::collections::BTreeSet;

impl OrderSystem {
    /// Delivers the orders whose journey ends this tick, in the order they were issued. One that a
    /// newer order has overtaken is dropped, or applied as if it had come in turn (`overtaken.rs`).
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
        let oldest_on_its_way = self.in_transit.iter().map(|t| t.order.seq).min();
        for item in due {
            let order = item.order;
            let newer = self.applied.newer_than(order.seq);
            let men = match order.target {
                OrderTarget::CommanderSelf => continue,
                OrderTarget::Group { .. } => {
                    if !self.deliver_to_group(
                        scenario,
                        subj,
                        player_faction,
                        terrain,
                        &order,
                        &newer,
                    ) {
                        continue;
                    }
                    None
                }
                OrderTarget::NearbyVoice { .. } => {
                    let mut heard: Vec<usize> = item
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
                        self.report_undelivered(&order, None, scenario, subj, terrain);
                        continue;
                    }
                    heard.retain(|&i| !overtaken::replaced_for(&newer, &order, i, scenario, subj));
                    self.apply_voiced(subj, player_faction, &heard, order.payload);
                    overtaken::keep_newer_zone(&newer, &heard, scenario, subj);
                    Some(heard)
                }
            };
            if oldest_on_its_way.is_some_and(|oldest| oldest < order.seq) {
                self.applied.record(order, men);
            }
        }
        self.applied
            .forget_unless_older_on_its_way(oldest_on_its_way);
    }

    /// Hands `order` to the squad it is for; false when nobody is left to take it or a newer order
    /// that has already arrived (`newer`) replaces it.
    fn deliver_to_group(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        player_faction: u32,
        terrain: Terrain<'_>,
        order: &CommandOrder,
        newer: &[AppliedOrder],
    ) -> bool {
        let OrderTarget::Group { group_id } = order.target else {
            return false;
        };
        let tick = subj.tick;
        let subtree = crate::groups::group_subtree_ids(&scenario.groups, group_id);
        let takers = overtaken::groups_still_taking(newer, order, &subtree, scenario);
        if !takers.contains(&group_id) {
            return false;
        }
        self.intel
            .friendly
            .order_sent(order, group_id, &takers, tick);
        if hierarchy::combat_effective_group_leader(scenario, subj.units, group_id).is_none() {
            self.report_undelivered(order, Some(group_id), scenario, subj, terrain);
            return false;
        }
        if order.plan.is_some() || order.payload.is_maneuver() {
            // A squad he leads himself takes him along, whatever he had set out to do before.
            if self
                .commanders_squad(scenario, subj.units)
                .is_some_and(|g| takers.contains(&g))
            {
                self.commander_self = CommanderSelfState::None;
            }
            // The squads under it follow the new order, not what they were told before.
            self.group_orders
                .retain(|g| g.group_id == group_id || !takers.contains(&g.group_id));
        } else if matches!(order.payload, OrderPayload::FireOnBeatenZone { .. }) {
            for g in &mut self.group_orders {
                if takers.contains(&g.group_id) {
                    g.beaten_zone = None;
                }
            }
        }
        if let Some(plan) = order.plan.clone() {
            self.install_group_plan(scenario, subj, group_id, &takers, plan);
        } else {
            self.apply_single_group_payload(scenario, subj, group_id, &takers, order.payload);
        }
        for (i, n) in newer.iter().enumerate() {
            if overtaken::disturbs(order, &n.order) {
                self.apply_again(scenario, subj, player_faction, &subtree, n, &newer[i + 1..]);
            }
        }
        true
    }

    /// Restores what the newer order `n` had set among `groups`, after an older one arrived late,
    /// except where an order in `later`, newer still, replaced it.
    fn apply_again(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        player_faction: u32,
        groups: &BTreeSet<u32>,
        n: &AppliedOrder,
        later: &[AppliedOrder],
    ) {
        let payload = n.order.payload;
        match (&n.men, n.order.target) {
            (Some(men), _) => {
                let men: Vec<usize> = men
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let u = &subj.units[i];
                        u.is_combat_effective()
                            && u.placement.group.is_some_and(|g| groups.contains(&g))
                            && !overtaken::replaced_for(later, &n.order, i, scenario, subj)
                    })
                    .collect();
                self.apply_voiced(subj, player_faction, &men, payload);
            }
            // A newer manoeuvre or plan has kept its squads out of the older order's way.
            (None, OrderTarget::Group { group_id })
                if n.order.plan.is_none() && !payload.is_maneuver() =>
            {
                let all = crate::groups::group_subtree_ids(&scenario.groups, group_id);
                let some: BTreeSet<u32> = all.intersection(groups).copied().collect();
                let some = overtaken::groups_still_taking(later, &n.order, &some, scenario);
                if some.is_empty() {
                    return;
                }
                self.apply_single_group_payload(scenario, subj, group_id, &some, payload);
                self.intel
                    .friendly
                    .order_sent(&n.order, group_id, &all, subj.tick);
            }
            _ => {}
        }
    }

    /// Applies an order called out nearby to the soldiers, by index, who heard it.
    fn apply_voiced(
        &mut self,
        subj: &mut OrderSubjects<'_>,
        player_faction: u32,
        heard: &[usize],
        payload: OrderPayload,
    ) {
        subj.mounts.apply_order(
            Receivers::Hearers(heard),
            subj.units,
            player_faction,
            payload,
        );
        for &idx in heard {
            let unit = &mut subj.units[idx];
            match payload {
                OrderPayload::FireOnBeatenZone { center, radius } => {
                    unit.combat.beaten_zone_order = Some((center, radius));
                }
                OrderPayload::SetFireDiscipline { discipline } => {
                    unit.doctrine.fire_discipline = discipline;
                }
                OrderPayload::CancelOrder => {
                    unit.combat.beaten_zone_order = None;
                    self.unit_overrides[idx] = None;
                }
                p if p.is_maneuver() => {
                    unit.combat.beaten_zone_order = None;
                    self.unit_overrides[idx] = Some(UnitOrderOverride {
                        payload,
                        delivered_tick: subj.tick,
                    });
                }
                _ => {}
            }
            unit.needs_decision = true;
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

    /// Starts `plan` for `group_id` with the soldiers of the groups in `subtree`.
    pub(super) fn install_group_plan(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        group_id: u32,
        subtree: &BTreeSet<u32>,
        plan: OrderPlan,
    ) {
        let tick = subj.tick;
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
            subtree,
            &mut self.unit_overrides,
            subj,
        );
    }

    fn apply_single_group_payload(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        group_id: u32,
        subtree: &BTreeSet<u32>,
        payload: OrderPayload,
    ) {
        let tick = subj.tick;
        if matches!(payload, OrderPayload::CancelOrder) {
            let mut dummy = queue::GroupPlanRuntime::new(group_id, scenario, subj.units, tick);
            queue::apply_payload_to_group(
                &mut dummy,
                subtree,
                scenario,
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
        if payload.is_maneuver() {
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
            subtree,
            scenario,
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
