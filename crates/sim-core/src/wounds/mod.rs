//! Two-layer wound and combat fitness model (ADR 0023).
//!
//! Owns `WoundSpec`, `WoundState`, combat-effect resolution (hits, self-medical, opportunistic
//! 1.5 m buddy field-dressing stabilization, both timed by `dressing`, ADR 0031), smooth
//! performance hooks (speed, dispersion, exertion, charge winded threshold), and re-exports
//! per-tick bleeding/attrition (`fitness`) and hit-zone/trauma tables (`zones`).
//!
//! Invariants:
//! - Units with `UnitSpec::wounds == None` (legacy test dummies) skip every wound hook and
//!   resolve flat HP damage identically to the legacy behavior.
//! - For wound-enabled units, `Unit::vitals.hp` IS Layer 1 `condition` (`0.0..=100.0`), so
//!   health bars, `fallback_hp`, and melee wound scaling stay in lockstep with zero desync.

#[cfg(test)]
mod care_tests;
pub(crate) mod dressing;
mod fitness;
#[cfg(test)]
mod tests;
mod zones;

pub(crate) use fitness::step_tick;
pub(crate) use zones::{HitSource, IncomingHit};
#[cfg(test)]
pub(crate) use {
    fitness::{HYDRATION_CONDITION_DRAIN_PER_S, NUTRITION_CONDITION_DRAIN_PER_S},
    zones::condition_loss_range,
};

use crate::{
    morale,
    types::{Behavior, HitZone, InjuryState, NonBattleCondition, Stance, WoundSnapshot},
    unit::Unit,
};

/// Per-unit-type wound & fitness constants (ADR 0023 §1–§3).
#[derive(Debug)]
pub(crate) struct WoundSpec {
    /// Reserved helmet protection hook (`0.0` for 1914 cloth caps; 1915+ Adrian/Stahlhelm > 0).
    pub head_armor_factor: f64,
    /// Opportunistic out-of-contact buddy stabilization reach in metres (ADR 0023 Q1: `1.5 m`).
    pub buddy_stabilize_radius: f64,
    /// Condition threshold at or below which a `LightlyWounded` soldier collapses to `Incapacitated`.
    pub collapse_condition: f64,
    /// Additional movement speed multiplier while `LightlyWounded`.
    pub light_wound_speed_factor: f64,
    /// Additional dispersion multiplier while `LightlyWounded`.
    pub light_wound_dispersion_mult: f64,
    /// Additional exertion gain multiplier while `LightlyWounded`.
    pub light_wound_exertion_mult: f64,
    /// Seconds a field dressing, his own or a comrade's, keeps him busy (ADR 0031 §2).
    pub dressing_seconds: f64,
}

/// Standard 1914 unarmored infantry wound & fitness specification (ADR 0023).
pub(crate) const STANDARD_WOUNDS: WoundSpec = WoundSpec {
    head_armor_factor: 0.0,
    buddy_stabilize_radius: 1.5,
    collapse_condition: 15.0,
    light_wound_speed_factor: 0.85,
    light_wound_dispersion_mult: 1.25,
    light_wound_exertion_mult: 1.30,
    dressing_seconds: 5.0,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct WoundState {
    pub spec: &'static WoundSpec,
    pub injury: InjuryState,
    pub bleeding_rate: f64,
    pub stabilized: bool,
    pub last_hit_zone: Option<HitZone>,
    pub non_battle: Option<NonBattleCondition>,
    pub condition_ceiling: f64,
    pub incapacitated_tick: Option<u32>,
    pub self_aid_attempted: bool,
    pub torso_hits: u8,
}

impl WoundState {
    pub(crate) fn new(
        spec: &'static WoundSpec,
        non_battle: Option<NonBattleCondition>,
    ) -> (Self, f64) {
        let ceiling = non_battle.map_or(100.0, |nb| fitness::profile(nb).condition_ceiling);
        (
            Self {
                spec,
                injury: InjuryState::Healthy,
                bleeding_rate: 0.0,
                stabilized: false,
                last_hit_zone: None,
                non_battle,
                condition_ceiling: ceiling,
                incapacitated_tick: None,
                self_aid_attempted: false,
                torso_hits: 0,
            },
            ceiling,
        )
    }

    pub(crate) fn snapshot(&self, current_hp: f64) -> WoundSnapshot {
        let killed = current_hp <= 0.0 || self.injury == InjuryState::Killed;
        WoundSnapshot {
            condition: if killed { 0.0 } else { current_hp },
            injury: if killed {
                InjuryState::Killed
            } else {
                self.injury
            },
            bleeding: !killed && self.bleeding_rate > 0.0,
            stabilized: !killed && self.stabilized,
            last_hit_zone: self.last_hit_zone,
            non_battle_condition: self.non_battle,
        }
    }
}

/// Smooth movement speed factor from condition and walking-wounded state (ADR 0023 §2–§3).
#[inline]
pub(crate) fn movement_factor(unit: &Unit) -> f64 {
    let Some(w) = &unit.vitals.wounds else {
        return 1.0;
    };
    let cond_frac = (unit.vitals.hp / unit.vitals.max_hp.max(1e-9)).clamp(0.0, 1.0);
    let base = 1.0 - 0.30 * (1.0 - cond_frac);
    if w.injury == InjuryState::LightlyWounded {
        base * w.spec.light_wound_speed_factor
    } else {
        base
    }
}

/// Smooth aim-dispersion multiplier from condition and walking-wounded state (ADR 0023 §2–§3).
#[inline]
pub(crate) fn dispersion_multiplier(unit: &Unit) -> f64 {
    let Some(w) = &unit.vitals.wounds else {
        return 1.0;
    };
    let cond_frac = (unit.vitals.hp / unit.vitals.max_hp.max(1e-9)).clamp(0.0, 1.0);
    let base = 1.0 + 0.60 * (1.0 - cond_frac);
    if w.injury == InjuryState::LightlyWounded {
        base * w.spec.light_wound_dispersion_mult
    } else {
        base
    }
}

/// Exertion accumulation multiplier from walking-wounded and non-battle conditions (ADR 0023 §2–§3).
#[inline]
pub(crate) fn exertion_multiplier(unit: &Unit) -> f64 {
    let Some(w) = &unit.vitals.wounds else {
        return 1.0;
    };
    let mut mult = w
        .non_battle
        .map_or(1.0, |nb| fitness::profile(nb).exertion_mult);
    if w.injury == InjuryState::LightlyWounded {
        mult *= w.spec.light_wound_exertion_mult;
    }
    mult
}

/// Scales the charge winded exertion threshold smoothly down with degraded condition (ADR 0023 §2).
#[inline]
pub(crate) fn winded_exertion_threshold(unit: &Unit, base_threshold: f64) -> f64 {
    if unit.vitals.wounds.is_none() {
        return base_threshold;
    }
    let cond_frac = (unit.vitals.hp / unit.vitals.max_hp.max(1e-9)).clamp(0.0, 1.0);
    base_threshold * (0.45 + 0.55 * cond_frac)
}

/// Continuous morale pressure from `NonBattleCondition::ChronicStress` (ADR 0023 §2).
#[inline]
pub(crate) fn chronic_morale_drain_per_second(unit: &Unit) -> f64 {
    unit.vitals
        .wounds
        .as_ref()
        .and_then(|w| w.non_battle)
        .map_or(0.0, |nb| fitness::profile(nb).morale_drain_per_s)
}

pub(super) fn clear_downed_state(unit: &mut Unit, behavior: Behavior) {
    unit.combat.behavior = behavior;
    unit.perception.target = None;
    unit.nav.goal = None;
    unit.nav.fallback_goal = None;
    unit.nav.route.clear();
    unit.melee = crate::melee::MeleeState::default();
    unit.needs_decision = false;
    if let Some(m) = unit.morale.as_mut() {
        m.stance_change = None;
    }
}

fn apply_hit(unit: &mut Unit, hit: IncomingHit, tick: u32, rng: &mut u64) {
    let Some(w) = unit.vitals.wounds else {
        return;
    };
    if unit.is_dead() {
        return;
    }
    let prone = unit
        .morale
        .as_ref()
        .is_some_and(|m| m.stance == Stance::Prone);
    let zone = zones::resolve_hit_zone(hit, unit.body().body_height(), prone, rng);
    let outcome = zones::resolve_trauma(
        zone,
        hit.damage,
        w.injury,
        unit.vitals.hp,
        w.torso_hits,
        w.spec,
        rng,
    );
    unit.vitals.hp = outcome.new_condition;
    if let Some(state) = unit.vitals.wounds.as_mut() {
        let prev_injury = state.injury;
        state.injury = outcome.injury;
        state.last_hit_zone = Some(outcome.zone);
        if outcome.zone == HitZone::Torso {
            state.torso_hits = state.torso_hits.saturating_add(1);
        }
        if outcome.bleeding_rate > 0.0 {
            state.bleeding_rate = state.bleeding_rate.max(outcome.bleeding_rate);
            state.stabilized = false;
        } else if outcome.injury == InjuryState::Killed {
            state.bleeding_rate = 0.0;
        }
        if outcome.injury == InjuryState::Incapacitated && prev_injury != InjuryState::Incapacitated
        {
            state.incapacitated_tick = Some(tick);
        }
    }
    match outcome.injury {
        InjuryState::Killed => clear_downed_state(unit, Behavior::Dead),
        InjuryState::Incapacitated => clear_downed_state(unit, Behavior::Incapacitated),
        InjuryState::LightlyWounded | InjuryState::Healthy => {
            if outcome.condition_loss > 0.0 {
                morale::events::record_wound(unit, outcome.condition_loss);
            }
        }
    }
}

/// Returns a usable medical item when the unit should self-treat under its `MedicalDoctrine`
/// (below `hp_threshold` or actively bleeding; ADR 0023 §3).
pub(crate) fn select_self_medical(
    u: &Unit,
    tick: u32,
    out_of_contact: bool,
) -> Option<crate::inventory::ItemId> {
    let med = &u.doctrine.medical;
    let hp_cutoff = u.vitals.max_hp * med.hp_threshold / 100.0;
    // A sick man's condition cannot rise above his ceiling: a dressing would do him no good there.
    let best = u.vitals.wounds.as_ref().map_or(u.vitals.max_hp, |w| {
        w.condition_ceiling.min(u.vitals.max_hp)
    });
    if !((u.vitals.hp <= hp_cutoff && u.vitals.hp < best) || u.is_bleeding()) {
        return None;
    }
    let due = u.combat.last_medical.is_none_or(|last| {
        tick.saturating_sub(last) as f64 * crate::definitions::STEP >= med.cooldown_seconds
    });
    if !due {
        return None;
    }
    let allowed = match med.policy {
        crate::types::MedicalPolicy::Never => false,
        crate::types::MedicalPolicy::OutOfContact => {
            out_of_contact
                && tick.saturating_sub(u.perception.last_contact) as f64 * crate::definitions::STEP
                    >= med.safe_seconds
        }
        crate::types::MedicalPolicy::LowHealth => true,
    };
    allowed
        .then(|| {
            u.inventory
                .find_usable_category(crate::types::ItemCategory::Medical)
        })
        .flatten()
}

/// Finds the lowest-ID unstabilized incapacitated ally within opportunistic buddy-stabilization
/// reach (`1.5 m` in `STANDARD_WOUNDS`, ADR 0023 Q1) that has not already been claimed this tick.
pub(crate) fn select_buddy_stabilize(
    rescuer_idx: usize,
    rescuer: &Unit,
    units: &[Unit],
    claimed: &[usize],
    out_of_contact: bool,
) -> Option<(crate::inventory::ItemId, usize)> {
    if !out_of_contact
        || !rescuer.combat.attack_ready()
        || rescuer.is_broken()
        || rescuer.doctrine.medical.policy == crate::types::MedicalPolicy::Never
    {
        return None;
    }
    let item = rescuer
        .inventory
        .find_usable_category(crate::types::ItemCategory::Medical)?;
    let radius = rescuer
        .vitals
        .wounds
        .as_ref()
        .map_or(STANDARD_WOUNDS.buddy_stabilize_radius, |w| {
            w.spec.buddy_stabilize_radius
        });
    let pos = rescuer.nav.position;
    let faction = rescuer.placement.faction;
    let patient_idx = units.iter().enumerate().find_map(|(idx, ally)| {
        (idx != rescuer_idx
            && !claimed.contains(&idx)
            && !crate::types::is_hostile(faction, ally.placement.faction)
            && ally.is_incapacitated()
            && ally.is_bleeding()
            && pos.distance(ally.nav.position) <= radius)
            .then_some(idx)
    })?;
    Some((item, patient_idx))
}

/// Resolves this tick's finished dressings and hits. A dressing closes the wounds it was put on, so
/// it comes first: a hit on the same tick opens a new wound, which bleeds.
pub(crate) fn resolve_combat_effects(
    units: &mut [Unit],
    hits: &[IncomingHit],
    heals: &[f64],
    buddy_aids: &[(usize, usize)],
    tick: u32,
    rng: &mut u64,
) {
    let mut was_low = vec![false; units.len()];
    for (slot, u) in was_low.iter_mut().zip(units.iter()) {
        *slot = u.is_low_hp();
    }
    for (u, &heal) in units.iter_mut().zip(heals) {
        if heal > 0.0 && u.can_act() {
            if let Some(w) = u.vitals.wounds.as_mut() {
                w.bleeding_rate = 0.0;
                if w.injury == InjuryState::LightlyWounded {
                    w.stabilized = true;
                }
            }
        }
    }
    for &(rescuer_idx, patient_idx) in buddy_aids {
        if units[rescuer_idx].can_act() && units[patient_idx].is_incapacitated() {
            if let Some(w) = units[patient_idx].vitals.wounds.as_mut() {
                w.bleeding_rate = 0.0;
                w.stabilized = true;
            }
        }
    }
    let mut legacy_damage = vec![0.0_f64; units.len()];
    for &hit in hits {
        let u = &mut units[hit.target_idx];
        u.perception.last_contact = tick;
        // A fresh hit interrupts any field dressing he was applying (ADR 0031 §2).
        dressing::interrupt(u);
        if u.vitals.wounds.is_some() {
            apply_hit(u, hit, tick, rng);
        } else {
            legacy_damage[hit.target_idx] += hit.damage;
        }
    }
    for (i, u) in units.iter_mut().enumerate() {
        let d = legacy_damage[i];
        if d > 0.0 {
            u.vitals.hp = (u.vitals.hp - d).max(0.0);
            if u.vitals.hp > 0.0 {
                morale::events::record_wound(u, d);
            } else {
                clear_downed_state(u, Behavior::Dead);
            }
        }
        let heal = heals[i];
        if heal > 0.0 && u.can_act() {
            let ceiling = u
                .vitals
                .wounds
                .map_or(f64::INFINITY, |w| w.condition_ceiling);
            u.vitals.hp = (u.vitals.hp + heal).min(ceiling.min(u.vitals.max_hp));
        }
        if u.can_act() && was_low[i] != u.is_low_hp() {
            u.needs_decision = true;
        }
    }
}
