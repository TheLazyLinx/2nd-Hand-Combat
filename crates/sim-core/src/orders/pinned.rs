//! Pinned soldiers and orders that conflict with the pin (ADR 0024 §4, 2026-12-05 amendment).
//!
//! Being `Pinned` does not guarantee disobedience; it changes its likelihood and its shape. When
//! an order first conflicts with a soldier's pin (`MoveAdvance` / `AssaultCharge` anywhere, or
//! `Hold` while exposed to a known threat) one seeded roll settles obey or disobey for that whole
//! order. An obeying soldier carries out the order and the morale gate's pin hold is lifted; a
//! disobeying one stays in cover (`RefusedAdvance` / `BalkedCharge`) or, caught in the open,
//! crawls to cover (`UnauthorizedFallback`). Disobedience never takes a soldier out of cover.
//! A pinned man who is also Shaken never obeys `AssaultCharge`, whatever he rolled.
//!
//! Invariants:
//! - The roll is a pure hash of `(scenario seed, unit id, order delivery tick)`: no draw from the
//!   battle RNG, so a pinned verdict never shifts any other random outcome.
//! - A verdict is settled once per `(unit, delivered order)` in `step_pre_decisions` and is
//!   reused unchanged until a new order is delivered; decisions only read it.
//! - Only the soldier's own known threats and terrain are read; never an unseen enemy.

use super::{compliance::too_shaken_to_charge, OrderDirective, OrderSystem};
use crate::{
    dispersion,
    morale::in_cover_from,
    perception::Sighting,
    terrain::Terrain,
    types::*,
    unit::{ThreatInfo, Unit},
};

/// Base chance a pinned soldier disobeys `MoveAdvance` (provisional).
pub(crate) const ADVANCE_BASE: f64 = 0.35;
/// Base chance a pinned soldier disobeys `AssaultCharge` (provisional).
pub(crate) const CHARGE_BASE: f64 = 0.55;
/// Base chance a pinned soldier exposed in the open disobeys `Hold` by crawling to cover.
pub(crate) const EXPOSED_HOLD_BASE: f64 = 0.35;
/// Added at full stress (suppression `100`); scales linearly from suppression `20`.
pub(crate) const STRESS_WEIGHT: f64 = 0.30;
/// Added when obeying would take the soldier out of cover.
pub(crate) const LEAVE_COVER_WEIGHT: f64 = 0.15;
/// Subtracted while a leader is within attenuated voice range.
pub(crate) const LEADER_IN_VOICE_WEIGHT: f64 = 0.25;
/// Bounds on the disobey chance: pinned soldiers are never certain either way.
pub(crate) const MIN_DISOBEY: f64 = 0.05;
pub(crate) const MAX_DISOBEY: f64 = 0.95;

const STRESS_FLOOR_SUPPRESSION: f64 = 20.0;
const ROLL_SALT: u64 = 0xd1b5_4a32_d192_ed03;

/// The settled obey/disobey outcome of one delivered order for one pinned soldier.
#[derive(Clone, Copy, Debug)]
pub(super) struct PinnedVerdict {
    delivered_tick: u32,
    payload: OrderPayload,
    obeys: bool,
}

/// What a `Pinned` soldier does with an order that conflicts with the pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PinnedResponse {
    /// Carries out the order; the morale gate's pin hold is lifted for it.
    Obey,
    /// In the open facing a known threat: crawls to the nearest safer cover.
    CrawlToCover,
    /// In cover: stays put and logs the refusal.
    Refuse(ComplianceEventKind),
}

/// An order that conflicts with a soldier's pin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Conflict {
    base: f64,
    exposed: bool,
    /// Logged when an in-cover soldier refuses; `None` for `Hold` (no conflict in cover).
    refusal: Option<ComplianceEventKind>,
}

fn is_pinned(unit: &Unit) -> bool {
    unit.morale
        .as_ref()
        .is_some_and(|m| m.kind() == MoraleStateKind::Pinned)
}

/// The conflict between `payload` and this soldier's pin, or `None` when the order stands as
/// given (not pinned, not a movement order, or `Hold` in cover). `threat` is the soldier's
/// primary known threat; with none he counts as in cover.
pub(crate) fn conflict(
    unit: &Unit,
    payload: OrderPayload,
    threat: Option<ThreatInfo>,
    terrain: Terrain<'_>,
) -> Option<Conflict> {
    if !is_pinned(unit) {
        return None;
    }
    let (base, refusal) = match payload {
        OrderPayload::MoveAdvance { .. } => {
            (ADVANCE_BASE, Some(ComplianceEventKind::RefusedAdvance))
        }
        OrderPayload::AssaultCharge { .. } => {
            (CHARGE_BASE, Some(ComplianceEventKind::BalkedCharge))
        }
        OrderPayload::Hold { .. } => (EXPOSED_HOLD_BASE, None),
        _ => return None,
    };
    let exposed = threat.is_some_and(|t| !in_cover_from(terrain, unit, t.position, t.body));
    (exposed || refusal.is_some()).then_some(Conflict {
        base,
        exposed,
        refusal,
    })
}

/// Chance this soldier disobeys the conflicting order: higher under heavier suppression and when
/// obeying means leaving cover, lower with a leader in voice range; clamped to `[5%, 95%]`.
pub(crate) fn disobey_chance(unit: &Unit, c: Conflict, leader_in_voice: bool) -> f64 {
    let suppression = unit.morale.as_ref().map_or(0.0, |m| m.suppression);
    let stress = ((suppression - STRESS_FLOOR_SUPPRESSION) / (100.0 - STRESS_FLOOR_SUPPRESSION))
        .clamp(0.0, 1.0);
    let leaves_cover = !c.exposed && c.refusal.is_some();
    let mut chance = c.base + STRESS_WEIGHT * stress;
    if leaves_cover {
        chance += LEAVE_COVER_WEIGHT;
    }
    if leader_in_voice {
        chance -= LEADER_IN_VOICE_WEIGHT;
    }
    chance.clamp(MIN_DISOBEY, MAX_DISOBEY)
}

/// Uniform `[0, 1)` roll for one delivered order, a pure function of seed, soldier and delivery.
pub(crate) fn order_roll(seed: u32, unit_id: u32, delivered_tick: u32) -> f64 {
    let mut state = (u64::from(seed) ^ ROLL_SALT)
        ^ ((u64::from(unit_id) << 32) | u64::from(delivered_tick))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    dispersion::next_uniform(&mut state)
}

/// Response of a pinned soldier to `payload`, or `None` when the order does not conflict with
/// the pin. `obeys` is the settled verdict; an unsettled conflict counts as disobedience, and so
/// does a charge while he is Shaken.
pub(crate) fn response(
    unit: &Unit,
    payload: OrderPayload,
    threat: Option<ThreatInfo>,
    terrain: Terrain<'_>,
    obeys: Option<bool>,
) -> Option<PinnedResponse> {
    let c = conflict(unit, payload, threat, terrain)?;
    let balks = matches!(payload, OrderPayload::AssaultCharge { .. }) && too_shaken_to_charge(unit);
    let obeys = obeys.filter(|_| !balks);
    Some(match (obeys, c.exposed, c.refusal) {
        (Some(true), _, _) => PinnedResponse::Obey,
        (_, true, _) | (_, false, None) => PinnedResponse::CrawlToCover,
        (_, false, Some(kind)) => PinnedResponse::Refuse(kind),
    })
}

/// True when `order` is a non-self order this pinned soldier settled to obey: his proposal for it
/// skips the morale gate's pin hold.
pub(crate) fn lifts_pin(
    unit: &Unit,
    order: OrderDirective,
    threat: Option<ThreatInfo>,
    terrain: Terrain<'_>,
) -> bool {
    !order.is_commander_self
        && response(unit, order.payload, threat, terrain, order.pinned_obeys)
            == Some(PinnedResponse::Obey)
}

/// The soldier's primary known threat as decisions see it: nearest currently seen enemy, else
/// the remembered primary.
fn decision_threat(unit: &Unit, seen: Option<&Vec<Sighting>>) -> Option<ThreatInfo> {
    seen.and_then(|s| s.first())
        .map(|s| ThreatInfo {
            position: s.position,
            body: s.body,
        })
        .or_else(|| {
            unit.perception.primary().map(|m| ThreatInfo {
                position: m.position,
                body: m.body,
            })
        })
}

impl OrderSystem {
    /// Settles one obey/disobey verdict per pinned soldier and delivered order the first time
    /// that order conflicts with the pin.
    pub(super) fn settle_pinned_verdicts(
        &mut self,
        scenario: &Scenario,
        units: &[Unit],
        terrain: Terrain<'_>,
        pre_observations: &[Vec<Sighting>],
    ) {
        if self.pinned_verdicts.len() != units.len() {
            self.pinned_verdicts.resize(units.len(), None);
        }
        for (i, unit) in units.iter().enumerate() {
            if !unit.can_act() || !is_pinned(unit) {
                continue;
            }
            let Some(d) = self.directive(i, units, scenario, terrain) else {
                continue;
            };
            if d.is_commander_self
                || self.pinned_verdicts[i]
                    .is_some_and(|v| v.delivered_tick == d.delivered_tick && v.payload == d.payload)
            {
                continue;
            }
            let threat = decision_threat(unit, pre_observations.get(i));
            let Some(c) = conflict(unit, d.payload, threat, terrain) else {
                continue;
            };
            let chance = disobey_chance(unit, c, d.leader_in_voice);
            self.pinned_verdicts[i] = Some(PinnedVerdict {
                delivered_tick: d.delivered_tick,
                payload: d.payload,
                obeys: order_roll(scenario.seed, unit.placement.id, d.delivered_tick) >= chance,
            });
        }
    }

    #[cfg(test)]
    pub(crate) fn pinned_verdict_for_test(&self, unit_idx: usize) -> Option<bool> {
        self.pinned_verdicts
            .get(unit_idx)
            .copied()
            .flatten()
            .map(|v| v.obeys)
    }

    /// The settled verdict for `unit_idx`'s current order, if any.
    pub(super) fn pinned_verdict(
        &self,
        unit_idx: usize,
        delivered_tick: u32,
        payload: OrderPayload,
    ) -> Option<bool> {
        self.pinned_verdicts
            .get(unit_idx)
            .copied()
            .flatten()
            .filter(|v| v.delivered_tick == delivered_tick && v.payload == payload)
            .map(|v| v.obeys)
    }
}
