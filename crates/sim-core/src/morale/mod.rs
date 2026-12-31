//! Suppression, morale, exertion, and stance (ADR 0014; fire postures, ADR 0025).
//!
//! Owns per-unit `MoraleState`, the execution hooks other systems call (`shooter_modifiers`,
//! `movement_factor`, `cooldown_multiplier`), stance transitions, the fire-posture choice
//! (`posture`), and re-exports the per-tick morale stage (`system`) and the decision gate (`gate`).
//!
//! Invariants:
//! - Units without `UnitSpec.morale` have no `MoraleState`; every hook returns the exact legacy
//!   value (`1.0` multipliers, unchanged modifiers), so legacy outcomes stay bit-identical.
//! - Combat only accumulates `pending_*` inputs; the morale stage consumes them on the next tick.
//! - Morale reads only the unit's own perception memory, physical events, and friendly state.

pub(crate) mod approach;
pub(crate) mod duck;
pub(crate) mod events;
mod gate;
pub(crate) mod noise;
pub(crate) mod posture;
mod system;
#[cfg(test)]
mod tests;

pub(crate) use gate::{
    gate, interim_routing_decision, keeps_routing_route, routing_decision, routing_threats,
    stay_where_rallied, stays_where_rallied,
};
#[cfg(test)]
pub(crate) use system::Edge;
pub(crate) use system::MoraleSystem;

use crate::{
    definitions::{MoraleSpec, UnitSpec, STEP},
    dispersion::ShooterModifiers,
    map,
    terrain::Terrain,
    types::{Behavior, MoraleSnapshot, MoraleStateKind, Point, Stance},
    unit::{Body, Unit},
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
    /// Shaken once, and as calm again as his section's losses let him be (`system/rally.rs`).
    Wary,
    Shaken,
    Broken,
}

impl Band {
    /// His nerve is too low to charge, pinned or not (ADR 0014, amendment of 30 December 2026).
    /// Broken men run instead.
    #[inline]
    pub(crate) fn too_shaken_to_charge(self) -> bool {
        self == Band::Shaken
    }
}

/// The moment a Broken man rallied.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rallied {
    pub tick: u32,
    /// Share of his section fallen by then.
    pub share_fallen: f64,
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
    /// Fire posture fitted to the primary threat (ADR 0027), kept between posture re-checks.
    pub fit: posture::Fit,
    pub band: Band,
    pub pinned: bool,
    pub surrendered: bool,
    /// A prisoner: since when a friend has been able to free him (`system/rescue.rs`).
    pub rescue_since: Option<u32>,
    pub fled: bool,
    /// Suppression accumulated by combat this tick, consumed by the next morale stage.
    pub pending_suppression: f64,
    /// Raw (unscaled) morale loss accumulated since the last morale stage.
    pub pending_loss: f64,
    /// Tick he last lost heart over a wound or a comrade's fall; 0 if never.
    pub last_loss_tick: u32,
    /// A friendly casualty shocked this unit since the last stage (charge attacker test).
    pub pending_casualty: bool,
    /// Weight of friendly deaths noticed this stage, resolved against the loss threshold.
    pub pending_noticed: f64,
    /// Decaying weight of recently noticed friendly losses (ADR 0014 §4 threshold).
    pub recent_losses: f64,
    /// Tick of the last charge shock check (ADR 0015 §9).
    pub last_shock_tick: Option<u32>,
    /// Tick of the protected search for the current routing decision, even if it found no exit.
    /// Interim routes and holds while waiting for a search have no such tick.
    pub routing_planned_tick: Option<u32>,
    /// Broken, but clear of the enemy and within earshot of an unbroken leader: he stops running
    /// (`system/rally.rs`).
    pub heeds_leader: bool,
    /// When he rallied; `None` if he never did or has been calm since.
    pub rallied: Option<Rallied>,
    /// He has broken in this battle, however often, and rallied from it (#311): history for the
    /// after-action report, never read by the battle.
    pub broke_once: bool,
    pub rallied_once: bool,
    /// Tick a hesitating soldier (morale below `broken_below`) breaks, if it has not recovered.
    pub breaking_at: Option<u32>,
    /// True when the latest morale gather observed solid cover against the unit's primary threat.
    pub in_cover: bool,
    /// How the soldier carries himself while moving under a known threat (ADR 0025 §6).
    pub approach: approach::Approach,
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
            fit: posture::Fit::upright(Stance::Standing),
            band: Band::Steady,
            pinned: false,
            surrendered: false,
            rescue_since: None,
            fled: false,
            broke_once: false,
            rallied_once: false,
            pending_suppression: 0.0,
            pending_loss: 0.0,
            last_loss_tick: 0,
            pending_casualty: false,
            pending_noticed: 0.0,
            recent_losses: 0.0,
            last_shock_tick: None,
            routing_planned_tick: None,
            heeds_leader: false,
            rallied: None,
            breaking_at: None,
            in_cover: false,
            approach: approach::Approach::Upright,
        }
    }

    /// Highest-precedence morale state: `Surrendered > Broken > Pinned > Shaken > Wary >
    /// Steady`.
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
        } else if self.band == Band::Wary {
            MoraleStateKind::Wary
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

/// What a Shaken soldier's `multiplier` is for a Wary one: half the penalty.
#[inline]
pub(crate) fn halfway(multiplier: f64) -> f64 {
    (1.0 + multiplier) / 2.0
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
        MoraleStateKind::Wary => halfway(spec.shaken_aim_multiplier),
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
    } else {
        let kneeling = match (m.stance, unit.standing_def.prone) {
            (Stance::Kneeling, Some(prone)) => prone.kneel_shooter_multiplier,
            _ => 1.0,
        };
        let rested = if m.in_cover
            && !m.pinned
            && !matches!(
                unit.combat.behavior,
                Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating
            ) {
            spec.rested_cover_aim_multiplier
        } else {
            1.0
        };
        modifiers.stance = kneeling.min(rested);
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

/// Movement budget multiplier from charging, exertion, Shaken hesitancy, routing, and rushes
/// under fire (`approach`). Exactly `1.0` for units that neither charge nor have morale. Crawl
/// and crouch speeds come from the posture specs themselves.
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
        Behavior::Advancing | Behavior::Investigating if m.band == Band::Wary => {
            factor *= halfway(spec.shaken_advance_multiplier);
        }
        _ => {}
    }
    if matches!(
        unit.combat.behavior,
        Behavior::Advancing | Behavior::Searching | Behavior::Investigating
    ) {
        let changing_stance = m.stance_change.is_some();
        factor *= approach::movement_multiplier(
            m.approach,
            approach::beat_id(unit),
            tick,
            changing_stance,
        );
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
    let target = match target {
        Stance::Kneeling if prone.kneeling.is_none() => Stance::Standing,
        other => other,
    };
    let already = m.stance_change.map(|(s, _)| s).unwrap_or(m.stance);
    if already == target {
        return;
    }
    if m.stance == target {
        m.stance_change = None;
        return;
    }
    let seconds = match (m.stance, target) {
        (_, Stance::Prone) => prone.down_seconds,
        (Stance::Prone, _) => prone.up_seconds,
        _ => prone.kneel_seconds,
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
            u.crouch = 0.0;
            duck::stand_down(u);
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
        // A crouch kept while getting down belonged to the posture he has left.
        u.crouch = 0.0;
        u.needs_decision = true;
    }
}

#[inline]
pub(crate) fn posture_def(standing: &'static UnitSpec, stance: Stance) -> &'static UnitSpec {
    match (stance, standing.prone) {
        (Stance::Prone, Some(prone)) => prone.posture,
        (Stance::Kneeling, Some(prone)) => prone.kneeling.unwrap_or(standing),
        _ => standing,
    }
}

/// True when `unit` stands in cover from a threat at `threat_pos`: protection (`1 - shot
/// fraction`) of at least the unit's `cover_protection_threshold`. Shared by the morale cover
/// input (ADR 0014 §4) and cover-aware disobedience (ADR 0024 §4). `false` without morale.
#[inline]
pub(crate) fn in_cover_from(
    terrain: Terrain<'_>,
    unit: &Unit,
    threat_pos: Point,
    threat_body: Body,
) -> bool {
    unit.morale.as_ref().is_some_and(|m| {
        1.0 - map::shot_fraction_t(
            terrain,
            threat_pos,
            unit.nav.position,
            threat_body,
            unit.body(),
        ) >= m.spec.cover_protection_threshold
    })
}
