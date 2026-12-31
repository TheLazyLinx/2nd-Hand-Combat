//! What the commander knows of the orders his squads are following (ADR 0021 §8, "Friendly fog").
//!
//! He knows what he sent and takes it as received when its journey ends. How a squad gets on with
//! it he learns only by seeing the squad's leader or from a report (`friendly.rs`), and that nobody
//! was left to take it only from the word of that.
//!
//! Invariant: presentation only; reads the order as he gave it, never the squad's own plan state.

use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

/// By group: its orders (`None`: none) and the tick that was true.
#[derive(Default)]
pub(super) struct KnownOrders(BTreeMap<u32, (u32, Option<ActiveGroupOrderSnapshot>)>);

impl KnownOrders {
    pub(super) fn shown(&self) -> impl Iterator<Item = &ActiveGroupOrderSnapshot> {
        self.0.values().filter_map(|(_, orders)| orders.as_ref())
    }

    /// Takes in how `group_id` stood at `tick`, unless something newer is known. Orders arrive
    /// before anyone reports on the same tick, so a report of that tick already covers them.
    pub(super) fn learn(
        &mut self,
        group_id: u32,
        orders: Option<ActiveGroupOrderSnapshot>,
        tick: u32,
    ) {
        if self
            .0
            .get(&group_id)
            .is_none_or(|(known, _)| tick >= *known)
        {
            self.0.insert(group_id, (tick, orders));
        }
    }

    /// `order` to `group_id` should have reached it at `tick`. `subtree` is that group and those
    /// under it.
    pub(super) fn sent(
        &mut self,
        order: &CommandOrder,
        group_id: u32,
        subtree: &BTreeSet<u32>,
        tick: u32,
    ) {
        let before = self.0.remove(&group_id).and_then(|(_, orders)| orders);
        let now = as_given(before, order, group_id, tick);
        // A cancel, a plan or a manoeuvre also replaces what the squads under it were told before.
        if now.is_none() || order.plan.is_some() || order.payload.is_maneuver() {
            for &group in subtree {
                self.0.insert(group, (tick, None));
            }
        } else if matches!(order.payload, OrderPayload::FireOnBeatenZone { .. }) {
            for (group, (_, orders)) in &mut self.0 {
                if let Some(orders) = orders.as_mut().filter(|_| subtree.contains(group)) {
                    orders.beaten_zone = None;
                    orders.beaten_zone_radius = None;
                }
            }
        }
        self.0.insert(group_id, (tick, now));
    }
}

/// The orders of a group that had `before` and has just taken `order`; `None` once cancelled.
fn as_given(
    before: Option<ActiveGroupOrderSnapshot>,
    order: &CommandOrder,
    group_id: u32,
    tick: u32,
) -> Option<ActiveGroupOrderSnapshot> {
    let mut now = before.unwrap_or(ActiveGroupOrderSnapshot {
        group_id,
        known_tick: tick,
        maneuver: None,
        beaten_zone: None,
        beaten_zone_radius: None,
        delivered_tick: tick,
        active_step_index: 0,
        total_steps: 0,
        active_branch: None,
        remaining_steps: Vec::new(),
        last_step_done: false,
    });
    now.known_tick = tick;
    let steps = match &order.plan {
        Some(plan) => plan.steps.clone(),
        None if order.payload.is_maneuver() => vec![OrderStep {
            payload: order.payload,
            advance_when: StepCompletion::Immediate,
        }],
        // Fire, formation and gun orders leave the squad's plan as it was.
        None => return take(&mut now, order.payload, tick).then_some(now),
    };
    now.active_branch = None;
    now.delivered_tick = tick;
    now.total_steps = steps.len() as u32;
    // Leading `Immediate` steps are carried out as the plan arrives.
    let mut current = 0;
    while let Some(step) = steps.get(current) {
        if !take(&mut now, step.payload, tick) {
            return None;
        }
        if step.advance_when != StepCompletion::Immediate || current + 1 == steps.len() {
            break;
        }
        current += 1;
    }
    now.active_step_index = current as u32;
    now.remaining_steps = steps[current.min(steps.len())..].to_vec();
    // A last step carried out as the plan arrives is done at once; one that waits on something he
    // cannot know about until he sees it or is told.
    now.last_step_done = current + 1 == steps.len()
        && steps[current].advance_when == StepCompletion::Immediate;
    Some(now)
}

/// Applies one payload; false when it cancels the squad's orders.
fn take(orders: &mut ActiveGroupOrderSnapshot, payload: OrderPayload, tick: u32) -> bool {
    match payload {
        OrderPayload::CancelOrder => return false,
        OrderPayload::FireOnBeatenZone { center, radius } => {
            orders.beaten_zone = Some(center);
            orders.beaten_zone_radius = Some(radius);
        }
        p if p.is_maneuver() => {
            orders.maneuver = Some(p);
            orders.beaten_zone = None;
            orders.beaten_zone_radius = None;
            orders.delivered_tick = tick;
        }
        _ => {}
    }
    true
}
