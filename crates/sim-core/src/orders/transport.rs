//! Swappable physical command/report delivery delay seam (ADR 0021 §6).
//!
//! Invariant: both commander -> squad live orders and distant squad -> commander contact reports
//! pass through `compute_delivery_ticks` so physical runner units can later replace the
//! running-speed timer without changing order or report semantics. Zero RNG.

use crate::{
    definitions::STEP,
    morale::noise,
    terrain::Terrain,
    types::{OrderPayload, OrderTransport},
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

/// Computes deterministic delivery delay (in 20 Hz ticks) and transport mode between `sender`
/// and `recipient`, respecting physical combat-noise voice attenuation (`noise::effective_voice_range`).
pub(crate) fn compute_delivery_ticks(
    sender: &Unit,
    recipient: &Unit,
    payload: Option<&OrderPayload>,
    _terrain: Terrain<'_>,
) -> (u32, OrderTransport) {
    let d = sender.nav.position.distance(recipient.nav.position);
    let voice_r = noise::effective_voice_range(sender, recipient);
    let whistle_r = if payload.is_some_and(is_whistle_payload) {
        voice_r * WHISTLE_RANGE_MULTIPLIER
    } else {
        voice_r
    };
    if d <= voice_r + 1e-9 {
        let ticks = (VOICE_ORDER_DELAY_SECONDS / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Voice)
    } else if d <= whistle_r + 1e-9 {
        let ticks = (WHISTLE_ORDER_DELAY_SECONDS / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Whistle)
    } else {
        let seconds = MESSENGER_DISPATCH_SECONDS + d / MESSENGER_RUN_SPEED_MPS;
        let ticks = (seconds / STEP).round().max(1.0) as u32;
        (ticks, OrderTransport::Messenger)
    }
}

/// Attenuated standalone voice radius for UI display around a commander unit.
#[inline]
pub(crate) fn commander_voice_range(commander: &Unit) -> f64 {
    let noise_level = commander.local_noise.clamp(0.0, 100.0);
    commander.def.voice_range * (1.0 - noise::MAX_VOICE_ATTENUATION * (noise_level / 100.0))
}
