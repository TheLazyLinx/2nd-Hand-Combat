//! Orders that arrive out of turn (ADR 0021 §5, amendment): a runner sent before a whistle signal
//! may come in after it. The squad must end up as if both had come in the order they were issued.
//!
//! An older order that a newer one replaces is dropped. One that only touches part of what a newer
//! one set (an old march order after a new fire zone) is applied, and the newer part put back.
//!
//! Invariant: only orders that overtook another still on its way are remembered, so when orders
//! arrive in turn, which is nearly always, delivery does nothing extra.

use super::OrderSubjects;
use crate::{groups::group_subtree_ids, types::*};
use std::collections::BTreeSet;

/// An order already carried out while an older one was still on its way.
#[derive(Clone, Debug)]
pub(super) struct AppliedOrder {
    pub order: CommandOrder,
    /// The soldiers, by index, who heard an order called out nearby; `None` for a squad order.
    pub men: Option<Vec<usize>>,
}

/// By order number, oldest first.
#[derive(Default)]
pub(super) struct AppliedOrders(Vec<AppliedOrder>);

impl AppliedOrders {
    pub(super) fn record(&mut self, order: CommandOrder, men: Option<Vec<usize>>) {
        let at = self.0.partition_point(|a| a.order.seq < order.seq);
        self.0.insert(at, AppliedOrder { order, men });
    }

    pub(super) fn newer_than(&self, seq: u32) -> Vec<AppliedOrder> {
        let from = self.0.partition_point(|a| a.order.seq <= seq);
        self.0[from..].to_vec()
    }

    /// Keeps only orders newer than `oldest`, the oldest one still on its way.
    pub(super) fn forget_unless_older_on_its_way(&mut self, oldest: Option<u32>) {
        self.0
            .retain(|a| oldest.is_some_and(|seq| seq < a.order.seq));
    }
}

/// Everything `order` makes a squad do: its plan's steps, or its one payload.
fn payloads(order: &CommandOrder) -> impl Iterator<Item = OrderPayload> + '_ {
    let steps = order.plan.iter().flat_map(|p| &p.steps).map(|s| s.payload);
    let single = order.plan.is_none().then_some(order.payload);
    steps.chain(single)
}

/// Whether nothing of `old` would be left had `new` come after it, for soldiers who took both. A
/// cancel leaves the formation and fire discipline ordered before it.
fn replaces(new: &CommandOrder, old: &CommandOrder) -> bool {
    use OrderPayload as P;
    let cancels = new.plan.is_none() && new.payload == P::CancelOrder;
    let moves = || cancels || new.plan.is_some() || new.payload.is_maneuver();
    if old.plan.is_some() {
        return moves();
    }
    match old.payload {
        P::MoveAdvance { .. }
        | P::Hold { .. }
        | P::AssaultCharge { .. }
        | P::FallBackRally { .. }
        | P::CancelOrder => moves(),
        P::FireOnBeatenZone { .. } => {
            cancels
                || payloads(new).any(|p| matches!(p, P::FireOnBeatenZone { .. }) || p.is_maneuver())
        }
        P::SetFormation { .. } => payloads(new).any(|p| matches!(p, P::SetFormation { .. })),
        P::SetFireDiscipline { .. } => {
            payloads(new).any(|p| matches!(p, P::SetFireDiscipline { .. }))
        }
        P::OrientEmplaced { mount_id: gun, .. } => payloads(new).any(|p| match p {
            P::OrientEmplaced { mount_id, .. } | P::RelocateEmplaced { mount_id, .. } => {
                mount_id == gun
            }
            P::FireOnBeatenZone { .. } | P::MoveAdvance { .. } | P::CancelOrder => true,
            P::Hold { position } => position.is_some(),
            _ => false,
        }),
        P::RelocateEmplaced { mount_id: gun, .. } => payloads(new).any(|p| match p {
            P::RelocateEmplaced { mount_id, .. } => mount_id == gun,
            P::MoveAdvance { .. } | P::Hold { .. } | P::CancelOrder => true,
            _ => false,
        }),
        P::RequestFire { .. } | P::CommanderMove { .. } | P::CommanderFollow { .. } => false,
    }
}

/// Whether carrying out `old` now would undo something `new` set that should stand.
pub(super) fn disturbs(old: &CommandOrder, new: &CommandOrder) -> bool {
    use OrderPayload as P;
    if old.plan.is_some() {
        return true;
    }
    match old.payload {
        P::SetFireDiscipline { .. } => matches!(new.payload, P::SetFireDiscipline { .. }),
        P::SetFormation { .. } | P::OrientEmplaced { .. } | P::RelocateEmplaced { .. } => false,
        _ => !matches!(
            new.payload,
            P::SetFormation { .. } | P::SetFireDiscipline { .. }
        ),
    }
}

/// The groups of `subtree` that still take `old`: those without a newer squad order replacing it.
pub(super) fn groups_still_taking(
    newer: &[AppliedOrder],
    old: &CommandOrder,
    subtree: &BTreeSet<u32>,
    scenario: &Scenario,
) -> BTreeSet<u32> {
    let mut takers = subtree.clone();
    for n in newer {
        if let OrderTarget::Group { group_id } = n.order.target {
            if replaces(&n.order, old) {
                let covered = group_subtree_ids(&scenario.groups, group_id);
                takers.retain(|g| !covered.contains(g));
            }
        }
    }
    takers
}

/// Whether soldier `idx` took the newer order `n`.
fn reached(n: &AppliedOrder, idx: usize, scenario: &Scenario, subj: &OrderSubjects<'_>) -> bool {
    match (&n.men, n.order.target) {
        (Some(men), _) => men.contains(&idx),
        (None, OrderTarget::Group { group_id }) => subj.units[idx]
            .placement
            .group
            .is_some_and(|g| group_subtree_ids(&scenario.groups, group_id).contains(&g)),
        _ => false,
    }
}

/// Whether soldier `idx`, who heard the shouted order `old`, has taken a newer one replacing it.
pub(super) fn replaced_for(
    newer: &[AppliedOrder],
    old: &CommandOrder,
    idx: usize,
    scenario: &Scenario,
    subj: &OrderSubjects<'_>,
) -> bool {
    newer
        .iter()
        .any(|n| replaces(&n.order, old) && reached(n, idx, scenario, subj))
}

/// After an older shouted order reached `heard` late: puts back the zones newer orders gave them.
pub(super) fn keep_newer_zone(
    newer: &[AppliedOrder],
    heard: &[usize],
    scenario: &Scenario,
    subj: &mut OrderSubjects<'_>,
) {
    for n in newer {
        if let (None, OrderPayload::FireOnBeatenZone { center, radius }) =
            (&n.order.plan, n.order.payload)
        {
            for &idx in heard {
                if reached(n, idx, scenario, subj) {
                    subj.units[idx].combat.beaten_zone_order = Some((center, radius));
                }
            }
        }
    }
}
