//! Magazines and reloading (ADR 0016 §3, ADR 0017 §4): loaded-round accounting, filling at
//! battle start, spending rounds, and reload planning and application.
//!
//! Invariants:
//! - A weapon without a `MagazineSpec` spends rounds straight from carried ammunition, exactly as
//!   the legacy path did (legacy-identical).
//! - Reloads are timed actions on the action cooldown (one action per soldier per tick). Rounds
//!   move from inventory into the magazine when the action starts; the cooldown blocks firing
//!   until it ends, so the round is unusable until the reload time has passed.

use crate::{
    definitions::{weapon_spec, MagazineSpec, Reload, WeaponSpec, STEP},
    inventory::InventoryError,
    unit::Unit,
};

/// A planned reload action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReloadPlan {
    pub entry_id: u32,
    pub rounds: u32,
    pub ticks: u32,
    /// The plan includes the one-off `setup_seconds` of a per-round sequence.
    pub with_setup: bool,
}

#[inline]
fn magazine(weapon: &WeaponSpec) -> Option<MagazineSpec> {
    weapon.magazine
}

/// Rounds in the held weapon's magazine, or `None` for weapons without one.
pub(crate) fn loaded(unit: &Unit, entry_id: u32) -> Option<u32> {
    let state = unit
        .combat
        .weapons
        .iter()
        .find(|w| w.entry_id == entry_id)?;
    magazine(weapon_spec(state.weapon)).map(|_| state.loaded)
}

/// True when the weapon has a round ready to fire (and no cylinder is open mid-reload).
pub(crate) fn can_fire(unit: &Unit, entry_id: u32, weapon: &WeaponSpec) -> bool {
    let Some(state) = unit.combat.weapons.iter().find(|w| w.entry_id == entry_id) else {
        return unit.inventory.can_use_item(weapon.ammo_item);
    };
    match magazine(weapon_spec(state.weapon)) {
        Some(_) => state.loaded > 0 && !state.reload_in_progress,
        None => unit.inventory.can_use_item(weapon.ammo_item),
    }
}

/// Loaded plus carried rounds for the held weapon (withdrawal doctrine, item actions).
pub(crate) fn rounds_available(unit: &Unit) -> u32 {
    let Some((entry_id, weapon_id)) = unit.inventory.held_weapon_entry() else {
        return 0;
    };
    let carried = unit.inventory.count_item(weapon_spec(weapon_id).ammo_item);
    carried.saturating_add(loaded(unit, entry_id).unwrap_or(0))
}

/// Fills every magazine from carried ammunition before the battle starts (untracked in `uses`).
pub(crate) fn fill_at_start(unit: &mut Unit) {
    for i in 0..unit.combat.weapons.len() {
        let weapon = weapon_spec(unit.combat.weapons[i].weapon);
        let Some(mag) = magazine(weapon) else {
            continue;
        };
        let mut moved = 0;
        while moved < mag.capacity
            && unit
                .inventory
                .take_stowed_consumable(weapon.ammo_item)
                .is_ok()
        {
            moved += 1;
        }
        unit.combat.weapons[i].loaded = moved;
    }
}

/// Spends one round: from the magazine, or from carried ammunition for magazine-less weapons.
pub(crate) fn spend_round(
    unit: &mut Unit,
    entry_id: u32,
    weapon: &WeaponSpec,
) -> Result<(), InventoryError> {
    let Some(state) = unit
        .combat
        .weapons
        .iter_mut()
        .find(|w| w.entry_id == entry_id)
    else {
        return unit.inventory.consume_item(weapon.ammo_item);
    };
    if magazine(weapon).is_none() {
        return unit.inventory.consume_item(weapon.ammo_item);
    }
    if state.loaded == 0 {
        return Err(InventoryError::Unavailable);
    }
    state.loaded -= 1;
    unit.inventory.record_ammo_use(weapon.ammo_item);
    Ok(())
}

/// Reload for the held weapon. `top_up` plans a single-round top-up of a partly filled magazine
/// (only when out of contact); otherwise only an empty magazine is refilled.
pub(crate) fn plan(unit: &Unit, top_up: bool) -> Option<ReloadPlan> {
    let (entry_id, weapon_id) = unit.inventory.held_weapon_entry()?;
    let weapon = weapon_spec(weapon_id);
    let mag = magazine(weapon)?;
    let state = unit
        .combat
        .weapons
        .iter()
        .find(|w| w.entry_id == entry_id)?;
    let carried = unit.inventory.count_item(weapon.ammo_item);
    let space = mag.capacity.saturating_sub(state.loaded);
    if carried == 0 || space == 0 || (!top_up && state.loaded > 0 && !state.reload_in_progress) {
        return None;
    }
    let ticks = |seconds: f64| (seconds / STEP).round().max(1.0) as u32;
    match mag.reload {
        Reload::PerRound {
            seconds,
            setup_seconds,
        } => {
            let with_setup = !state.reload_in_progress && setup_seconds > 0.0;
            let total = seconds + if with_setup { setup_seconds } else { 0.0 };
            Some(ReloadPlan {
                entry_id,
                rounds: 1,
                ticks: ticks(total),
                with_setup,
            })
        }
        Reload::Clip {
            rounds,
            seconds,
            single_round_seconds,
        } => {
            if space >= rounds || state.loaded == 0 {
                return Some(ReloadPlan {
                    entry_id,
                    rounds: rounds.min(space).min(carried),
                    ticks: ticks(seconds),
                    with_setup: false,
                });
            }
            // No room for a full clip: only an out-of-contact top-up, one cartridge at a time.
            single_round_seconds
                .filter(|_| top_up)
                .map(|single| ReloadPlan {
                    entry_id,
                    rounds: 1,
                    ticks: ticks(single),
                    with_setup: false,
                })
        }
    }
}

/// Starts a planned reload: moves rounds into the magazine and occupies the action cooldown.
pub(crate) fn apply(unit: &mut Unit, plan: ReloadPlan, tick: u32) {
    let Some(idx) = unit
        .combat
        .weapons
        .iter()
        .position(|w| w.entry_id == plan.entry_id)
    else {
        return;
    };
    let weapon = weapon_spec(unit.combat.weapons[idx].weapon);
    // ADR 0026 §5: an aim-skilled soldier reloads slower when wounded, tired, or (by his drill)
    // suppressed, and the reload takes his rifle off the target.
    let ticks = if unit.def.aim.is_some() {
        unit.combat.aim.interrupt();
        (f64::from(plan.ticks) * crate::aim::timing::cycle_multiplier(unit)).round() as u32
    } else {
        plan.ticks
    };
    let mut moved = 0;
    while moved < plan.rounds
        && unit
            .inventory
            .take_stowed_consumable(weapon.ammo_item)
            .is_ok()
    {
        moved += 1;
    }
    let carried = unit.inventory.count_item(weapon.ammo_item);
    let capacity = magazine(weapon).map_or(0, |m| m.capacity);
    let state = &mut unit.combat.weapons[idx];
    state.loaded += moved;
    state.reload_until = tick + ticks;
    if plan.with_setup {
        state.reload_in_progress = true;
    }
    if state.loaded >= capacity || carried == 0 {
        state.reload_in_progress = false;
    }
    unit.combat.set_attack_cooldown(ticks);
}

/// Finishes a reload under way at `tick` at once: the magazine is filled from what he carries.
pub(crate) fn finish_reload(unit: &mut Unit, tick: u32) {
    for i in 0..unit.combat.weapons.len() {
        let state = unit.combat.weapons[i];
        let under_way = tick < state.reload_until && unit.combat.action_cooldown > 0;
        if !(under_way || state.reload_in_progress) {
            continue;
        }
        let weapon = weapon_spec(state.weapon);
        let capacity = magazine(weapon).map_or(0, |m| m.capacity);
        let mut loaded = state.loaded;
        while loaded < capacity
            && (unit.inventory)
                .take_stowed_consumable(weapon.ammo_item)
                .is_ok()
        {
            loaded += 1;
        }
        let state = &mut unit.combat.weapons[i];
        (state.loaded, state.reload_until) = (loaded, 0);
        state.reload_in_progress = false;
    }
}

#[cfg(test)]
#[path = "magazine_tests.rs"]
mod tests;
