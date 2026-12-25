//! Non-battle fitness profiles, sustainment condition drain, active bleeding progression,
//! and opportunistic incapacitated self-bandaging (ADR 0023 §2–§3).
//!
//! Invariant: `step_tick` runs once per simulation tick before `SpatialGrid::rebuild`, so any
//! soldier who collapses to `Incapacitated` or bleeds out to `Killed` leaves the spatial grid
//! on the same tick without stale targeting or combat queries.

use crate::{
    definitions::{STEP, TUNING},
    dispersion,
    types::{Behavior, InjuryState, ItemCategory, MedicalPolicy, NonBattleCondition},
    unit::Unit,
};

/// Delay before an incapacitated soldier carrying a dressing attempts one self-stabilization check.
const SELF_AID_DELAY_TICKS: u32 = (3.0 / STEP) as u32;
/// Probability that an incapacitated soldier carrying a dressing manages to staunch their own bleeding.
const SELF_AID_SUCCESS_CHANCE: f64 = 0.45;
/// Maximum condition drain per second from severe nutrition or hydration shortage.
pub(crate) const NUTRITION_CONDITION_DRAIN_PER_S: f64 = 0.08;
pub(crate) const HYDRATION_CONDITION_DRAIN_PER_S: f64 = 0.12;
/// Minimum condition floor from non-trauma sustainment drain alone on a healthy soldier.
const SUSTAINMENT_HEALTHY_FLOOR: f64 = 15.5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct NonBattleProfile {
    pub condition_ceiling: f64,
    /// Hydration lost on top of the normal drain, as a share of it.
    pub extra_hydration_drain: f64,
    pub exertion_mult: f64,
    pub morale_drain_per_s: f64,
}

#[inline]
pub(crate) const fn profile(condition: NonBattleCondition) -> NonBattleProfile {
    match condition {
        NonBattleCondition::Dysentery => NonBattleProfile {
            condition_ceiling: 72.0,
            extra_hydration_drain: 0.35,
            exertion_mult: 1.20,
            morale_drain_per_s: 0.0,
        },
        NonBattleCondition::Exhausted => NonBattleProfile {
            condition_ceiling: 75.0,
            extra_hydration_drain: 0.0,
            exertion_mult: 1.25,
            morale_drain_per_s: 0.0,
        },
        NonBattleCondition::ChronicStress => NonBattleProfile {
            condition_ceiling: 82.0,
            extra_hydration_drain: 0.0,
            exertion_mult: 1.0,
            morale_drain_per_s: 0.35,
        },
    }
}

/// Advances non-battle attrition, sustainment condition drain, active bleeding, collapse checks,
/// and incapacitated self-bandaging for all wound-enabled units.
pub(crate) fn step_tick(units: &mut [Unit], tick: u32, rng: &mut u64) {
    let threshold = TUNING.shortage_threshold;
    for u in units.iter_mut() {
        if u.vitals.wounds.is_none() || u.is_dead() || u.is_fled() {
            continue;
        }
        let present = u.is_present();
        let was_low = u.is_low_hp();

        if present {
            if let Some(nb) = u.vitals.wounds.as_ref().and_then(|w| w.non_battle) {
                let extra = profile(nb).extra_hydration_drain * TUNING.hydration_drain_per_second;
                if extra > 0.0 {
                    u.sustainment.hydration = (u.sustainment.hydration - extra * STEP).max(0.0);
                }
            }
            let mut deficit_drain = 0.0;
            if u.sustainment.nutrition < threshold {
                deficit_drain += NUTRITION_CONDITION_DRAIN_PER_S
                    * ((threshold - u.sustainment.nutrition) / threshold);
            }
            if u.sustainment.hydration < threshold {
                deficit_drain += HYDRATION_CONDITION_DRAIN_PER_S
                    * ((threshold - u.sustainment.hydration) / threshold);
            }
            if deficit_drain > 0.0 {
                let floor = if u.injury() == InjuryState::Healthy {
                    SUSTAINMENT_HEALTHY_FLOOR
                } else {
                    0.0
                };
                u.vitals.hp = (u.vitals.hp - deficit_drain * STEP).max(floor);
            }
        }

        // One-shot incapacitated self-stabilization check (ADR 0023 Q1).
        let should_try_self_aid = u.vitals.wounds.as_ref().is_some_and(|w| {
            w.injury == InjuryState::Incapacitated
                && w.bleeding_rate > 0.0
                && !w.self_aid_attempted
                && w.incapacitated_tick
                    .is_some_and(|t| tick.saturating_sub(t) >= SELF_AID_DELAY_TICKS)
        });
        if should_try_self_aid {
            if let Some(w) = u.vitals.wounds.as_mut() {
                w.self_aid_attempted = true;
            }
            if u.doctrine.medical.policy != MedicalPolicy::Never {
                if let Some(item) = u.inventory.find_usable_category(ItemCategory::Medical) {
                    if dispersion::next_uniform(rng) < SELF_AID_SUCCESS_CHANCE
                        && u.inventory.use_item_by_id(item).is_ok()
                    {
                        if let Some(w) = u.vitals.wounds.as_mut() {
                            w.bleeding_rate = 0.0;
                            w.stabilized = true;
                        }
                    }
                }
            }
        }

        let (bleeding_rate, injury, collapse_condition) = match u.vitals.wounds.as_ref() {
            Some(w) => (w.bleeding_rate, w.injury, w.spec.collapse_condition),
            None => continue,
        };
        if bleeding_rate > 0.0 {
            u.vitals.hp = (u.vitals.hp - bleeding_rate * STEP).max(0.0);
        }

        match injury {
            InjuryState::LightlyWounded if u.vitals.hp <= collapse_condition => {
                if let Some(w) = u.vitals.wounds.as_mut() {
                    w.injury = InjuryState::Incapacitated;
                    w.incapacitated_tick = Some(tick);
                }
                super::clear_downed_state(u, Behavior::Incapacitated);
            }
            InjuryState::Incapacitated if u.vitals.hp <= 0.0 => {
                if let Some(w) = u.vitals.wounds.as_mut() {
                    w.injury = InjuryState::Killed;
                    w.bleeding_rate = 0.0;
                }
                super::clear_downed_state(u, Behavior::Dead);
            }
            _ => {
                if u.can_act() && was_low != u.is_low_hp() {
                    u.needs_decision = true;
                }
            }
        }
    }
}
