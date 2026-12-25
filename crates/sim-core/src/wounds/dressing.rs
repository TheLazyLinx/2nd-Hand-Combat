//! Timed field dressing (ADR 0031 §2, amending ADR 0023 §3 and Q1): a soldier bandaging his own
//! wound or stabilizing a bleeding comrade is busy for `WoundSpec::dressing_seconds`, firing
//! nothing meanwhile, and the dressing takes effect only when it is finished.
//!
//! Invariants:
//! - A dressing in progress is interrupted (no effect, the dressing kept) by his going down,
//!   breaking or routing, melee contact, a fresh hit on him, or (stabilizing a comrade) the
//!   patient no longer bleeding or out of reach.
//! - A man bandaging a comrade on the march stops beside him until it is done; only the fight or
//!   his own flight takes him away.
//! - Units without a `WoundSpec` (legacy test dummies) dress instantly, as before ADR 0031.
//! - Consumes no RNG.

use crate::{consumables, definitions::STEP, inventory::ItemId, types::Behavior, unit::Unit};

/// A field dressing being applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Dressing {
    pub item: ItemId,
    /// The bleeding, incapacitated comrade being stabilized; `None` for his own wound.
    pub patient: Option<usize>,
    /// Tick the dressing is done.
    pub done_tick: u32,
}

/// Ticks a field dressing takes this soldier; `0` (instant) for legacy units without wounds.
pub(crate) fn dressing_ticks(unit: &Unit) -> u32 {
    unit.vitals
        .wounds
        .as_ref()
        .map_or(0, |w| (w.spec.dressing_seconds / STEP).round() as u32)
}

/// Starts a timed dressing, pausing his fire for its length. `false` when his dressings are
/// instant, so the caller applies it at once.
pub(crate) fn begin(unit: &mut Unit, item: ItemId, patient: Option<usize>, tick: u32) -> bool {
    let ticks = dressing_ticks(unit);
    if ticks == 0 {
        return false;
    }
    unit.combat.dressing = Some(Dressing {
        item,
        patient,
        done_tick: tick.saturating_add(ticks),
    });
    unit.combat.set_attack_cooldown(ticks);
    unit.combat.aim.interrupt();
    true
}

/// Whether he stays beside the comrade he is bandaging instead of walking on.
pub(crate) fn stays_beside_patient(unit: &Unit) -> bool {
    unit.combat.dressing.is_some_and(|d| d.patient.is_some())
        && matches!(
            unit.combat.behavior,
            Behavior::Searching
                | Behavior::Investigating
                | Behavior::Advancing
                | Behavior::Defending
        )
}

/// Abandons a dressing in progress; he is free to act at once.
pub(crate) fn interrupt(unit: &mut Unit) {
    if unit.combat.dressing.take().is_some() {
        unit.combat.action_cooldown = 0;
    }
}

fn interrupted(units: &[Unit], idx: usize, dressing: Dressing) -> bool {
    let u = &units[idx];
    if !u.can_act() || u.is_broken() || u.combat.behavior == Behavior::Routing || u.melee.contact {
        return true;
    }
    dressing.patient.is_some_and(|p| {
        let patient = &units[p];
        let reach = u
            .vitals
            .wounds
            .as_ref()
            .map_or(super::STANDARD_WOUNDS.buddy_stabilize_radius, |w| {
                w.spec.buddy_stabilize_radius
            });
        !(patient.is_incapacitated() && patient.is_bleeding())
            || u.nav.position.distance(patient.nav.position) > reach
    })
}

/// Interrupts or finishes every dressing in progress. A finished one uses up its item; his own
/// adds its healing to `heals`, a comrade's adds `(rescuer, patient)` to `buddy_aids`, both
/// applied by `resolve_combat_effects` at the end of the stage.
pub(crate) fn advance(
    units: &mut [Unit],
    tick: u32,
    heals: &mut [f64],
    buddy_aids: &mut Vec<(usize, usize)>,
) {
    for i in 0..units.len() {
        let Some(dressing) = units[i].combat.dressing else {
            continue;
        };
        if interrupted(units, i, dressing) {
            interrupt(&mut units[i]);
            continue;
        }
        if tick < dressing.done_tick {
            continue;
        }
        let u = &mut units[i];
        u.combat.dressing = None;
        if u.inventory.use_item_by_id(dressing.item).is_err() {
            continue;
        }
        match dressing.patient {
            None => heals[i] = consumables::heal_amount(dressing.item),
            Some(patient) => buddy_aids.push((i, patient)),
        }
    }
}
