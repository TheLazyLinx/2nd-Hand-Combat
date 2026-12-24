//! Close combat and the bayonet (ADR 0015): per-unit `MeleeState`, effective melee/bayonet specs,
//! post-movement contact detection and pairing, initiative, disengagement free strikes, and the
//! strike contest probability. `contact` finds who is in reach; `actions` chooses what a soldier in contact or charging does.
//!
//! Invariants:
//! - Only units whose held weapon has a `MeleeSpec` take part as strikers; legacy weapons have
//!   none, so `query_radius` is `0.0` and combat never calls `update_contacts` in legacy battles.
//! - Contact and pairing read post-movement positions of present, non-surrendered hostiles that
//!   are physically within reach (touching distance needs no perception).
//! - Strike randomness is drawn by combat from the battle RNG in unit-index (= ID) order, and
//!   strike damage joins the same simultaneous damage pass as shots and blasts.

pub(crate) mod actions;
mod blade;
mod contact;
mod strike;
#[cfg(test)]
mod tests;

pub(crate) use blade::{
    blade_out, carried_blade, draw_at_start, drawn_blade, should_sheathe, start_drawing,
    start_sheathing, wants_cold_steel,
};
pub(crate) use contact::{broken_in_contact, update_contacts};
pub(crate) use strike::resolve_strike;

use crate::{
    definitions::{bayonet_spec, BayonetSpec, Grip, MeleeSpec, MELEE, STEP},
    types::*,
    unit::Unit,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct MeleeState {
    /// Current melee opponent: nearest hostile within this unit's own reach (ties: lower ID).
    pub opponent: Option<u32>,
    /// Any hostile within `max(own reach, its reach)`: the unit holds and fights.
    pub contact: bool,
    /// With no `opponent`: the nearest hostile who reaches him from beyond his own reach (ties:
    /// lower ID). He cannot strike him, but he can shoot him.
    pub outreached_by: Option<u32>,
    pub strike_cooldown: u32,
    /// Hostile IDs within own reach after the previous combat stage (for disengagement).
    pub reach_contacts: Vec<u32>,
    /// Disengagement free strike granted this tick (target unit index).
    pub free_strike: Option<usize>,
    /// The next strike is the first after arriving by charge.
    pub charge_bonus: bool,
    /// Last tick the unit was charging or in contact (blade sheathing, ADR 0017 §3).
    pub engaged_tick: u32,
}

/// Bayonet currently fixed (and finished fixing) on the held weapon.
pub(crate) fn fixed_bayonet(unit: &Unit, tick: u32) -> Option<&'static BayonetSpec> {
    let (entry_id, _) = unit.inventory.held_weapon_entry()?;
    let state = unit
        .combat
        .weapons
        .iter()
        .find(|w| w.entry_id == entry_id)?;
    let item = state.bayonet?;
    (tick >= state.bayonet_ready)
        .then(|| bayonet_spec(item))
        .flatten()
}

/// True while a bayonet is being fixed (the fix action has started but not finished).
pub(crate) fn fixing_bayonet(unit: &Unit, tick: u32) -> bool {
    unit.inventory
        .held_weapon_entry()
        .is_some_and(|(entry_id, _)| {
            unit.combat
                .weapons
                .iter()
                .any(|w| w.entry_id == entry_id && w.bayonet.is_some() && tick < w.bayonet_ready)
        })
}

/// A compatible bayonet the unit carries but has not fixed.
pub(crate) fn unfixed_bayonet(unit: &Unit) -> Option<&'static BayonetSpec> {
    let (entry_id, _) = unit.inventory.held_weapon_entry()?;
    let weapon = unit.inventory.held_weapon_spec()?;
    let state = unit
        .combat
        .weapons
        .iter()
        .find(|w| w.entry_id == entry_id)?;
    if state.bayonet.is_some() {
        return None;
    }
    weapon
        .compatible_bayonets
        .iter()
        .find(|&&item| unit.inventory.count_item(item) > 0)
        .and_then(|&item| bayonet_spec(item))
}

/// Effective melee mode: the fixed bayonet, else the held weapon's butt stroke.
pub(crate) fn melee_spec(unit: &Unit, tick: u32) -> Option<MeleeSpec> {
    if let Some(blade) = drawn_blade(unit, tick) {
        return Some(blade.melee);
    }
    if blade_out(unit) {
        return None; // still drawing
    }
    if let Some(bayonet) = fixed_bayonet(unit, tick) {
        return Some(bayonet.melee);
    }
    unit.inventory.held_weapon_spec().and_then(|w| w.melee)
}

/// Edge-to-edge melee reach (metres) derived from real weapon lengths and the soldier's body
/// (ADR 0017 §8): the tip's distance from the attacker's centre minus its body radius.
pub(crate) fn reach(unit: &Unit, tick: u32) -> Option<f64> {
    let spec = melee_spec(unit, tick)?;
    if let Some(blade) = drawn_blade(unit, tick) {
        let blade_m = blade.blade_length_mm as f64 / 1000.0;
        return Some(tip_distance(unit, spec.grip, 0.0, 0.0, blade_m) - unit.def.body_radius);
    }
    let weapon = unit.inventory.held_weapon_entry().map(|(_, w)| w);
    let rifle_m = weapon
        .and_then(crate::inventory::weapon_item)
        .map_or(0.0, |item| item.length_mm as f64 / 1000.0);
    let projection_m = fixed_bayonet(unit, tick).map_or(0.0, |b| b.projection_mm as f64 / 1000.0);
    Some(tip_distance(unit, spec.grip, rifle_m, projection_m, 0.0) - unit.def.body_radius)
}

/// Tip distance from the body centre for a grip (ADR 0017 §8 table).
fn tip_distance(unit: &Unit, grip: Grip, rifle_m: f64, projection_m: f64, blade_m: f64) -> f64 {
    let body = unit.def;
    match grip {
        Grip::TwoHandThrust => {
            rifle_m + projection_m - MELEE.rear_grip_from_butt_m
                + MELEE.two_hand_extension_m
                + MELEE.lunge_m
        }
        Grip::ButtStroke => {
            body.shoulder_offset_m + body.arm_length_m + MELEE.butt_stroke_fraction * rifle_m
        }
        Grip::OneHandCut => {
            body.shoulder_offset_m
                + body.arm_length_m
                + blade_m
                + MELEE.guard_to_hand_m
                + MELEE.lunge_m
        }
    }
}

/// Reach the unit could bring to bear: its current reach, or a carried blade's reach when
/// doctrine allows drawing it (used for contact before the blade is out).
fn potential_reach(unit: &Unit, tick: u32) -> Option<f64> {
    reach(unit, tick).or_else(|| {
        let blade = carried_blade(unit).filter(|_| wants_cold_steel(unit))?;
        let blade_m = blade.blade_length_mm as f64 / 1000.0;
        Some(tip_distance(unit, blade.melee.grip, 0.0, 0.0, blade_m) - unit.def.body_radius)
    })
}

/// True when the unit can fight hand to hand: a melee-capable weapon or a carried blade.
#[inline]
pub(crate) fn can_melee(unit: &Unit) -> bool {
    unit.inventory
        .held_weapon_spec()
        .is_some_and(|w| w.melee.is_some())
        || carried_blade(unit).is_some()
}

/// Spatial query radius covering the longest possible reach plus two body radii; `0.0` when no
/// unit can strike (melee disabled, legacy path).
pub(crate) fn query_radius(units: &[Unit]) -> f64 {
    let mut reach: f64 = 0.0;
    let mut body: f64 = 0.0;
    for u in units {
        body = body.max(u.standing_def.body_radius);
        if let Some(blade) = carried_blade(u) {
            let blade_m = blade.blade_length_mm as f64 / 1000.0;
            reach = reach.max(tip_distance(u, blade.melee.grip, 0.0, 0.0, blade_m));
        }
        let Some((_, weapon_id)) = u.inventory.held_weapon_entry() else {
            continue;
        };
        let weapon = crate::definitions::weapon_spec(weapon_id);
        let rifle_m = crate::inventory::weapon_item(weapon_id)
            .map_or(0.0, |item| item.length_mm as f64 / 1000.0);
        if let Some(m) = weapon.melee {
            reach = reach.max(tip_distance(u, m.grip, rifle_m, 0.0, 0.0));
        }
        for &item in weapon.compatible_bayonets {
            if let Some(b) = bayonet_spec(item) {
                let projection = b.projection_mm as f64 / 1000.0;
                reach = reach.max(tip_distance(u, b.melee.grip, rifle_m, projection, 0.0));
            }
        }
    }
    if reach > 0.0 {
        reach + 2.0 * body
    } else {
        0.0
    }
}

/// Fixes a carried compatible bayonet before the battle starts (`bayonet: fixed` doctrine).
pub(crate) fn fix_at_start(unit: &mut Unit) {
    if unit.doctrine.bayonet != BayonetPolicy::Fixed {
        return;
    }
    let Some(bayonet) = unfixed_bayonet(unit) else {
        return;
    };
    let Some((entry_id, _)) = unit.inventory.held_weapon_entry() else {
        return;
    };
    if let Some(state) = unit
        .combat
        .weapons
        .iter_mut()
        .find(|w| w.entry_id == entry_id)
    {
        state.bayonet = Some(bayonet.item);
        state.bayonet_ready = 0;
    }
}

/// Starts fixing a bayonet: the action occupies the action cooldown for `fix_seconds`.
pub(crate) fn start_fixing(unit: &mut Unit, entry_id: u32, bayonet: &BayonetSpec, tick: u32) {
    let ticks = (bayonet.fix_seconds / STEP).round().max(1.0) as u32;
    unit.combat.set_attack_cooldown(ticks);
    if let Some(state) = unit
        .combat
        .weapons
        .iter_mut()
        .find(|w| w.entry_id == entry_id)
    {
        state.bayonet = Some(bayonet.item);
        state.bayonet_ready = tick + ticks;
    }
}

#[inline]
fn morale_factor(unit: &Unit) -> f64 {
    match unit.morale.as_ref().map(|m| m.kind()) {
        Some(MoraleStateKind::Shaken) => 0.8,
        Some(MoraleStateKind::Wary) => 0.9,
        Some(MoraleStateKind::Pinned) => 0.7,
        _ => 1.0,
    }
}

#[inline]
fn condition(unit: &Unit) -> f64 {
    let exertion = unit.morale.as_ref().map_or(0.0, |m| m.exertion);
    let exertion_f = 1.0 - MELEE.melee_exertion_penalty * exertion / 100.0;
    let wound_f = 0.5 + 0.5 * unit.vitals.hp / unit.vitals.max_hp.max(1e-9);
    unit.def.melee_skill * exertion_f * morale_factor(unit) * wound_f
}

/// Probability that `attacker`'s strike lands: `A / (A + D / n)` (ADR 0015 §4).
pub(crate) fn strike_probability(
    attacker: &Unit,
    defender: &Unit,
    n_attackers: usize,
    tick: u32,
) -> f64 {
    let Some(spec) = melee_spec(attacker, tick) else {
        return 0.0;
    };
    let charge_f = if attacker.melee.charge_bonus {
        MELEE.charge_impact_bonus
    } else {
        1.0
    };
    let a = spec.attack * condition(attacker) * charge_f;
    let base_defence = melee_spec(defender, tick).map_or(MELEE.unarmed_defence, |m| m.defence);
    let prone_f = if defender
        .morale
        .as_ref()
        .is_some_and(|m| m.stance == Stance::Prone)
    {
        MELEE.prone_melee_defence
    } else {
        1.0
    };
    let d = base_defence * condition(defender) * prone_f / n_attackers.max(1) as f64;
    if a + d <= 0.0 {
        0.0
    } else {
        a / (a + d)
    }
}

/// Number of contact hostiles whose current opponent is `defender_id`.
pub(crate) fn attackers_on(units: &[Unit], defender_id: u32) -> usize {
    units
        .iter()
        .filter(|u| u.melee.contact && u.melee.opponent == Some(defender_id))
        .count()
}
