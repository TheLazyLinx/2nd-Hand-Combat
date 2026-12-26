//! Swappable physical command/report delivery delay seam (ADR 0021 §6, ADR 0024 §1).
//!
//! Invariant: both commander -> squad live orders and distant squad -> commander contact/event
//! reports pass through `compute_delivery_ticks` so physical runner units can later replace the
//! running-speed timer without changing order or report semantics. Zero RNG.

use super::experience;
use crate::{
    definitions::STEP,
    morale::noise,
    terrain::Terrain,
    types::{OfficerExperience, OrderPayload, OrderPlan, OrderTransport},
    unit::Unit,
};

// Provisional command-delay & compliance constants (ADR 0021 §6–§7, §9).
pub(crate) const WHISTLE_RANGE_MULTIPLIER: f64 = 1.35;
pub(crate) const VOICE_ORDER_DELAY_SECONDS: f64 = 1.0;
pub(crate) const WHISTLE_ORDER_DELAY_SECONDS: f64 = 1.5;
pub(crate) const MESSENGER_DISPATCH_SECONDS: f64 = 2.0;
pub(crate) const MESSENGER_RUN_SPEED_MPS: f64 = 3.1;
pub(crate) const HANDOVER_DISRUPTION_SECONDS: f64 = 4.0;
pub(crate) const SHAKEN_ORDER_HESITATION_SECONDS: f64 = 2.0;
pub(crate) const MIN_FOLLOW_DISTANCE_M: f64 = 3.0;
pub(crate) const MAX_FOLLOW_DISTANCE_M: f64 = 80.0;

/// True when `payload` is a simple signal audible at whistle range (ADR 0021 §6).
/// Multi-step queues and plans carrying Plan B/C contingencies are too complex for whistle signals
/// and must travel by voice or messenger.
#[inline]
pub(crate) fn is_whistle_payload(payload: &OrderPayload) -> bool {
    matches!(
        payload,
        OrderPayload::Hold { .. }
            | OrderPayload::MoveAdvance { .. }
            | OrderPayload::AssaultCharge { .. }
            | OrderPayload::SetFireDiscipline { .. }
    )
}

#[inline]
pub(crate) fn is_whistle_order(payload: &OrderPayload, plan: Option<&OrderPlan>) -> bool {
    if let Some(p) = plan {
        if p.steps.len() > 1 || !p.contingencies.is_empty() {
            return false;
        }
    }
    is_whistle_payload(payload)
}

/// Computes deterministic base delivery delay (in 20 Hz ticks) and transport mode between
/// `sender` and `recipient`, respecting physical combat-noise voice attenuation.
pub(crate) fn compute_delivery_ticks(
    sender: &Unit,
    recipient: &Unit,
    payload: Option<&OrderPayload>,
    _terrain: Terrain<'_>,
) -> (u32, OrderTransport) {
    compute_delivery_ticks_with_plan(sender, recipient, payload, None, _terrain)
}

/// Plan-aware variant of `compute_delivery_ticks`.
pub(crate) fn compute_delivery_ticks_with_plan(
    sender: &Unit,
    recipient: &Unit,
    payload: Option<&OrderPayload>,
    plan: Option<&OrderPlan>,
    _terrain: Terrain<'_>,
) -> (u32, OrderTransport) {
    let (from, to) = (sender.nav.position, recipient.nav.position);
    let voice_r = noise::effective_voice_range(sender, recipient);
    let d = from.distance(to);
    let called = sender.combat.command_area.distance(from, to, voice_r);
    let whistle_r = if payload.is_some_and(|p| is_whistle_order(p, plan)) {
        voice_r * WHISTLE_RANGE_MULTIPLIER
    } else {
        voice_r
    };
    if called <= voice_r + 1e-9 {
        let ticks = (VOICE_ORDER_DELAY_SECONDS / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Voice)
    } else if called <= whistle_r + 1e-9 {
        let ticks = (WHISTLE_ORDER_DELAY_SECONDS / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Whistle)
    } else {
        let seconds = MESSENGER_DISPATCH_SECONDS + d / MESSENGER_RUN_SPEED_MPS;
        let ticks = (seconds / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Messenger)
    }
}

/// Ticks for a report over `distance` m: `report_delay_seconds` when `heard` by voice, otherwise a
/// runner (dispatch plus the run, as `compute_delivery_ticks` times a messenger).
pub(crate) fn report_delay_ticks(distance: f64, heard: bool, report_delay_seconds: f64) -> u32 {
    let seconds = if heard {
        report_delay_seconds
    } else {
        MESSENGER_DISPATCH_SECONDS + distance / MESSENGER_RUN_SPEED_MPS
    };
    (seconds / STEP).round().max(1.0) as u32
}

/// Applies commander experience dispatch friction (`Green 1.20×` .. `Master 0.85×`) plus soft
/// span-of-command overload (`+1.0 s` per excess active group) to base delivery ticks (ADR 0024 §1).
#[inline]
pub(crate) fn apply_experience_delay(
    base_ticks: u32,
    exp: OfficerExperience,
    active_direct_groups: u32,
) -> u32 {
    let mult = experience::profile(exp).friction_multiplier;
    let scaled = ((base_ticks as f64) * mult).round().max(1.0) as u32;
    let overload = experience::overload_delay_ticks(exp, active_direct_groups);
    scaled.saturating_add(overload)
}

/// Attenuated standalone voice radius for UI display around a commander unit.
#[inline]
pub(crate) fn commander_voice_range(commander: &Unit) -> f64 {
    let noise_level = commander.local_noise.clamp(0.0, 100.0);
    commander.def.voice_range * (1.0 - noise::MAX_VOICE_ATTENUATION * (noise_level / 100.0))
}
