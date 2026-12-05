//! Suppression, morale, exertion, and stance (ADR 0014).
//!
//! Owns per-unit `MoraleState`, the execution hooks other systems call (`shooter_modifiers`,
//! `movement_factor`, `cooldown_multiplier`), stance transitions, and re-exports the per-tick
//! morale stage (`system`) and the decision gate (`gate`).
//!
//! Invariants:
//! - Units without `UnitSpec.morale` have no `MoraleState`; every hook returns the exact legacy
//!   value (`1.0` multipliers, unchanged modifiers), so legacy outcomes stay bit-identical.
//! - Combat only accumulates `pending_*` inputs; the morale stage consumes them on the next tick.
//! - Morale reads only the unit's own perception memory, physical events, and friendly state.

pub(crate) mod events;
mod gate;
pub(crate) mod noise;
mod system;
#[cfg(test)]
mod tests;

pub(crate) use gate::{
    gate, interim_routing_decision, keeps_routing_route, routing_decision, routing_threats,
};
pub(crate) use system::MoraleSystem;

use crate::{
    definitions::{MoraleSpec, UnitSpec, STEP},
    dispersion::ShooterModifiers,
    types::{Behavior, MoraleSnapshot, MoraleStateKind, Stance},
    unit::Unit,
};

/// Deterministic per-unit spread in `0..=window` ticks (no RNG): a multiplicative hash spreads
/// neighbouring IDs across the window. Used for break hesitation and routing replans.
#[inline]
pub(crate) fn id_spread(id: u32, window: u32) -> u32 {
    (id.wrapping_mul(2_654_435_761) >> 16) % (window + 1)
}

/// Morale band latch with hysteresis (ADR 0014 §6). `Pinned` and `Surrendered` are separate latches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Band {
    Steady,
    Shaken,
    Broken,
}

#[derive(Clone, Debug)]
pub(crate) struct MoraleState {
    pub spec: &'static MoraleSpec,
    pub morale: f64,
    pub suppression: f64,
    pub exertion: f64,
    pub stance: Stance,
    /// Pending stance change and the tick at which it completes.
    pub stance_change: Option<(Stance, u32)>,
    pub band: Band,
    pub pinned: bool,
    pub surrendered: bool,
    pub fled: bool,
    /// Suppression accumulated by combat this tick, consumed by the next morale stage.
    pub pending_suppression: f64,
    /// Raw (unscaled) morale loss accumulated since the last morale stage.
    pub pending_loss: f64,
    /// A friendly casualty shocked this unit since the last stage (charge attacker test).
    pub pending_casualty: bool,
    /// Weight of friendly deaths noticed this stage, resolved against the loss threshold.
    pub pending_noticed: f64,
    /// Decaying weight of recently noticed friendly losses (ADR 0014 §4 threshold).
    pub recent_losses: f64,
    /// Tick of the last charge shock check (ADR 0015 §9).
    pub last_shock_tick: Option<u32>,
    /// Tick the current routing route was planned (option E replan bound).
    pub routing_planned_tick: Option<u32>,
    /// True when waiting for a budgeted protected routing search on a blocked retreat (M7).
    /// Prevents `cornered` from treating "awaiting turn" as "confirmed no escape".
    pub awaiting_routing_search: bool,
    /// Tick a hesitating soldier (morale below `broken_below`) breaks, if it has not recovered.
    pub breaking_at: Option<u32>,
    /// True when the latest morale gather observed solid cover against the unit's primary threat.
    pub in_cover: bool,
}

impl MoraleState {
    pub(crate) fn new(spec: &'static MoraleSpec) -> Self {
        Self {
            spec,
            morale: spec.base_morale,
            suppression: 0.0,
            exertion: 0.0,
            stance: Stance::Standing,
            stance_change: None,
            band: Band::Steady,
            pinned: false,
            surrendered: false,
            fled: false,
            pending_suppression: 0.0,
            pending_loss: 0.0,
            pending_casualty: false,
            pending_noticed: 0.0,
            recent_losses: 0.0,
            last_shock_tick: None,
            routing_planned_tick: None,
            awaiting_routing_search: false,
            breaking_at: None,
            in_cover: false,
        }
    }

    /// Highest-precedence morale state: `Surrendered > Broken > Pinned > Shaken > Steady`.
    #[inline]
    pub(crate) fn kind(&self) -> MoraleStateKind {
        if self.surrendered {
            MoraleStateKind::Surrendered
        } else if self.band == Band::Broken {
            MoraleStateKind::Broken
        } else if self.pinned {
            MoraleStateKind::Pinned
        } else if self.band == Band::Shaken {
            MoraleStateKind::Shaken
        } else {
            MoraleStateKind::Steady
        }
    }

    pub(crate) fn snapshot(&self) -> MoraleSnapshot {
        MoraleSnapshot {
            state: self.kind(),
            morale: self.morale,
            suppression: self.suppression,
            exertion: self.exertion,
            stance: self.stance,
        }
    }

    /// Adds suppression from one physical event (taking the caller's per-event maximum).
    #[inline]
    pub(crate) fn add_suppression(&mut self, amount: f64) {
        if amount > 0.0 {
            self.pending_suppression += amount;
        }
    }
}

/// Live shooter modifiers (ADR 0014 §7, ADR 0015 §1). Returns
/// `ShooterModifiers::with_moving(moving)` unchanged for units without morale or a fixed bayonet.
pub(crate) fn shooter_modifiers(unit: &Unit, moving: f64, tick: u32) -> ShooterModifiers {
    let mut modifiers = ShooterModifiers::with_moving(moving);
    modifiers.wounds = crate::wounds::dispersion_multiplier(unit);
    if let Some(bayonet) = crate::melee::fixed_bayonet(unit, tick) {
        modifiers.equipment = bayonet.shooter_multiplier;
    }
    let Some(m) = &unit.morale else {
        return modifiers;
    };
    let spec = m.spec;
    modifiers.suppression = 1.0 + spec.suppression_aim_factor * m.suppression / 100.0;
    modifiers.fatigue = 1.0 + spec.exertion_aim_factor * m.exertion / 100.0;
    modifiers.morale = match m.kind() {
        MoraleStateKind::Shaken => spec.shaken_aim_multiplier,
        MoraleStateKind::Pinned => spec.pinned_aim_multiplier,
        _ => 1.0,
    };
    if m.stance == Stance::Prone {
        // Calm prone steadies aim; a Pinned soldier hugging ground under heavy fire does not get
        // the prone marksmanship bonus on top of being pinned.
        if !m.pinned {
            if let Some(prone) = unit.standing_def.prone {
                modifiers.stance = prone.shooter_multiplier;
            }
        }
    } else if m.in_cover
        && !m.pinned
        && !matches!(
            unit.combat.behavior,
            Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating
        )
    {
        modifiers.stance = spec.rested_cover_aim_multiplier;
    }
    modifiers
}

/// Weapon cooldown multiplier: Pinned units fire less often. Exactly `1.0` without morale.
#[inline]
pub(crate) fn cooldown_multiplier(unit: &Unit) -> f64 {
    match &unit.morale {
        Some(m) if m.kind() == MoraleStateKind::Pinned => m.spec.pinned_cooldown_multiplier,
        _ => 1.0,
    }
}

/// Movement budget multiplier from charging, exertion, Shaken hesitancy, and routing. Exactly
/// `1.0` for units that neither charge nor have morale. Prone crawl speed comes from the prone
/// posture spec itself.
pub(crate) fn movement_factor(unit: &Unit, tick: u32) -> f64 {
    let charge = if unit.combat.behavior == Behavior::Charging {
        charge_speed(unit, tick)
    } else {
        1.0
    };
    let Some(m) = &unit.morale else {
        return charge;
    };
    let spec = m.spec;
    let mut factor =
        charge * (1.0 - spec.exertion_move_penalty * ((m.exertion - 50.0).max(0.0) / 50.0));
    match unit.combat.behavior {
        Behavior::Routing => factor *= spec.rout_speed_multiplier,
        Behavior::Advancing | Behavior::Investigating if m.band == Band::Shaken => {
            factor *= spec.shaken_advance_multiplier;
        }
        _ => {}
    }
    factor
}

/// Charge run multiplier: full only once any bayonet the doctrine wants is fixed, and back to
/// walking pace once winded (ADR 0015 §8).
fn charge_speed(unit: &Unit, tick: u32) -> f64 {
    let winded_cap = crate::wounds::winded_exertion_threshold(
        unit,
        crate::definitions::MELEE.charge_winded_exertion,
    );
    let winded = unit
        .morale
        .as_ref()
        .is_some_and(|m| m.exertion >= winded_cap);
    let on_charge = unit.doctrine.bayonet == crate::types::BayonetPolicy::OnCharge;
    let blade_pending = crate::melee::carried_blade(unit).is_some()
        && crate::melee::drawn_blade(unit, tick).is_none();
    let waiting_for_bayonet = crate::melee::fixing_bayonet(unit, tick)
        || (on_charge && crate::melee::unfixed_bayonet(unit).is_some())
        || (on_charge && blade_pending);
    if winded || waiting_for_bayonet {
        1.0
    } else {
        unit.def.charge_speed_multiplier
    }
}

/// Requests a stance change that completes after the spec's transition time. The transition
/// occupies the action cooldown so it obeys the one-action-per-tick rule.
pub(crate) fn request_stance(unit: &mut Unit, target: Stance, tick: u32) {
    let Some(prone) = unit.standing_def.prone else {
        return;
    };
    let Some(m) = unit.morale.as_mut() else {
        return;
    };
    let already = m.stance_change.map(|(s, _)| s).unwrap_or(m.stance);
    if already == target {
        return;
    }
    if m.stance == target {
        m.stance_change = None;
        return;
    }
    let seconds = match target {
        Stance::Prone => prone.down_seconds,
        Stance::Standing => prone.up_seconds,
    };
    let ticks = (seconds / STEP).round().max(1.0) as u32;
    m.stance_change = Some((target, tick + ticks));
    unit.combat.set_attack_cooldown(ticks);
}

/// Completes due stance transitions before perception so pre- and post-movement sight within a
/// tick both use the same body geometry.
pub(crate) fn apply_stance_transitions(units: &mut [Unit], tick: u32) {
    for u in units.iter_mut() {
        let can_act = u.can_act();
        let Some(m) = u.morale.as_mut() else {
            continue;
        };
        if !can_act {
            m.stance_change = None;
            continue;
        }
        let Some((target, ready)) = m.stance_change else {
            continue;
        };
        if tick < ready {
            continue;
        }
        m.stance = target;
        m.stance_change = None;
        u.def = posture_def(u.standing_def, target);
        u.needs_decision = true;
    }
}

#[inline]
pub(crate) fn posture_def(standing: &'static UnitSpec, stance: Stance) -> &'static UnitSpec {
    match (stance, standing.prone) {
        (Stance::Prone, Some(prone)) => prone.posture,
        _ => standing,
    }
}
