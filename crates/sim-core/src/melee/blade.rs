//! Officer blades and weapon switching (ADR 0017 §1–§3): a sabre or sword worn on the belt is
//! drawn or sheathed as a timed action; while drawn the pistol is holstered (no firing) and the
//! blade supplies the melee mode.
//!
//! Invariant: units carrying no blade never enter these paths, so riflemen and legacy units are
//! unchanged. The cold-steel policy is the `bayonet` doctrine field (ADR 0017 §3).

use crate::{
    definitions::{blade_spec, BladeSpec, MELEE, STEP},
    types::BayonetPolicy,
    unit::Unit,
};

/// A blade the unit carries (drawn or not).
pub(crate) fn carried_blade(unit: &Unit) -> Option<&'static BladeSpec> {
    if let Some((item, _)) = unit.combat.blade {
        return blade_spec(item);
    }
    unit.inventory
        .blade_items()
        .find_map(|item| blade_spec(item).filter(|_| unit.inventory.count_item(item) > 0))
}

/// True while a blade is drawn or being drawn: the firearm cannot be used.
#[inline]
pub(crate) fn blade_out(unit: &Unit) -> bool {
    unit.combat.blade.is_some()
}

/// The drawn blade once fully drawn.
pub(crate) fn drawn_blade(unit: &Unit, tick: u32) -> Option<&'static BladeSpec> {
    let (item, ready) = unit.combat.blade?;
    (tick >= ready).then(|| blade_spec(item)).flatten()
}

/// May this unit use cold steel at all under its doctrine?
#[inline]
pub(crate) fn wants_cold_steel(unit: &Unit) -> bool {
    unit.doctrine.bayonet != BayonetPolicy::Never
}

/// Starts drawing a blade (timed, on the action cooldown). Holstering the sidearm closes any
/// in-progress revolver reload cleanly.
pub(crate) fn start_drawing(unit: &mut Unit, blade: &BladeSpec, tick: u32) {
    let ticks = (blade.draw_seconds / STEP).round().max(1.0) as u32;
    unit.combat.set_attack_cooldown(ticks);
    for w in &mut unit.combat.weapons {
        w.reload_in_progress = false;
        w.reload_until = 0;
    }
    unit.combat.blade = Some((blade.item, tick + ticks));
    unit.combat.sheathing_blade = None;
}

/// Sheathes the drawn blade (timed); the firearm is usable again once the cooldown ends.
pub(crate) fn start_sheathing(unit: &mut Unit, blade: &BladeSpec, tick: u32) {
    let ticks = (blade.sheathe_seconds / STEP).round().max(1.0) as u32;
    unit.combat.set_attack_cooldown(ticks);
    unit.combat.blade = None;
    unit.combat.sheathing_blade = Some((blade.item, tick + ticks));
}

/// `onCharge` soldiers sheathe after a quiet spell: out of contact, not charging, and no seen
/// hostile within `charge_distance` for `sheathe_after_seconds`. `fixed` never sheathes.
pub(crate) fn should_sheathe(unit: &Unit, tick: u32, nearest_seen: Option<f64>) -> bool {
    if unit.doctrine.bayonet != BayonetPolicy::OnCharge || drawn_blade(unit, tick).is_none() {
        return false;
    }
    let quiet_ticks = (MELEE.sheathe_after_seconds / STEP).round() as u32;
    !unit.melee.contact
        && unit.combat.behavior != crate::types::Behavior::Charging
        && tick.saturating_sub(unit.melee.engaged_tick) >= quiet_ticks
        && nearest_seen.is_none_or(|d| d > unit.doctrine.charge_distance)
}

/// Blade drawn before battle under `fixed` (ADR 0017 §3).
pub(crate) fn draw_at_start(unit: &mut Unit) {
    if unit.doctrine.bayonet != BayonetPolicy::Fixed {
        return;
    }
    if let Some(blade) = carried_blade(unit) {
        unit.combat.blade = Some((blade.item, 0));
    }
}
