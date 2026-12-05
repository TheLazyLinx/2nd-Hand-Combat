//! Active soldier disobedience compliance rules & bounded deduplicated event log (ADR 0024 §4).
//!
//! Covers all four active disobedience kinds strictly from local/perceived soldier state:
//! - `RefusedDangerCloseFire`: `FireOnBeatenZone` withheld by known-friendly reticence.
//! - `BalkedCharge`: `AssaultCharge` refused by a `Shaken` soldier without leader in voice range
//!   (or under heavy suppression `>= 45`).
//! - `UnauthorizedFallback`: `Hold` ignored by a `Shaken` + (`LightlyWounded` or `suppression >= 65`)
//!   soldier without leader in voice range, pulling back locally to safer cover.
//! - `BrokeFireDiscipline`: `Volley` soldier waiting on volley window while `Shaken`
//!   (`suppression >= 40`) with a seen hostile `<= 40 m` pops an early shot (25%/s seeded roll).
//!
//! Invariant: zero unseen-enemy reads; `ComplianceLog` deduplicates per `(group_id, kind)` over a
//! 5 s cooldown window and caps retained entries at 32.

use crate::{definitions::STEP, morale::noise, types::*, unit::Unit};

/// Suppression threshold at which a `Shaken` soldier balks at an ordered `AssaultCharge`.
pub(crate) const BALKED_CHARGE_SUPPRESSION: f64 = 45.0;
/// Suppression threshold at which a leaderless `Shaken` soldier executes an unauthorized fallback.
pub(crate) const UNAUTHORIZED_FALLBACK_SUPPRESSION: f64 = 65.0;
/// Suppression threshold for breaking `Volley` fire discipline (ADR 0024 §4).
pub(crate) const BROKE_DISCIPLINE_SUPPRESSION: f64 = 40.0;
/// Maximum distance (m) to a directly visible enemy for breaking `Volley` fire discipline.
pub(crate) const BROKE_DISCIPLINE_ENEMY_RANGE_M: f64 = 40.0;
/// Annualized per-second probability (`25%/s`, ADR 0024 Q2) of breaking `Volley` fire discipline.
pub(crate) const BROKE_DISCIPLINE_PROB_PER_SECOND: f64 = 0.25;

const DEDUP_WINDOW_SECONDS: f64 = 5.0;
const MAX_RECENT_COMPLIANCE: usize = 32;
const MAX_RECENT_CONTINGENCIES: usize = 32;

/// True when `unit_idx` is its own squad's acting leader or within attenuated voice range of a
/// combat-effective squad acting leader or active faction commander.
pub(crate) fn has_leader_in_voice(
    unit_idx: usize,
    units: &[Unit],
    scenario: &Scenario,
    active_commander_id: Option<u32>,
) -> bool {
    let unit = &units[unit_idx];
    if let Some(gid) = unit.placement.group {
        if let Some(leader_id) =
            super::hierarchy::combat_effective_group_leader(scenario, units, gid)
        {
            if leader_id == unit.placement.id {
                return true;
            }
            if let Ok(lidx) = units.binary_search_by_key(&leader_id, |u| u.placement.id) {
                let leader = &units[lidx];
                if leader.is_combat_effective() {
                    let voice = noise::effective_voice_range(unit, leader);
                    if unit.nav.position.distance(leader.nav.position) <= voice + 1e-9 {
                        return true;
                    }
                }
            }
        }
    }
    if let Some(cmd_id) = active_commander_id {
        if cmd_id == unit.placement.id {
            return true;
        }
        if let Ok(cidx) = units.binary_search_by_key(&cmd_id, |u| u.placement.id) {
            let cmd = &units[cidx];
            if cmd.placement.faction == unit.placement.faction && cmd.is_combat_effective() {
                let voice = noise::effective_voice_range(unit, cmd);
                if unit.nav.position.distance(cmd.nav.position) <= voice + 1e-9 {
                    return true;
                }
            }
        }
    }
    false
}

/// Evaluates whether `unit` actively disobeys an ordered `Hold` with `UnauthorizedFallback`
/// (ADR 0024 §4): `Shaken` + (`LightlyWounded` or `suppression >= 65`) + no leader in voice range.
#[inline]
pub(crate) fn should_unauthorized_fallback(unit: &Unit, leader_in_voice: bool) -> bool {
    if leader_in_voice {
        return false;
    }
    let Some(m) = &unit.morale else {
        return false;
    };
    if m.kind() != MoraleStateKind::Shaken {
        return false;
    }
    unit.injury() == InjuryState::LightlyWounded
        || m.suppression >= UNAUTHORIZED_FALLBACK_SUPPRESSION - 1e-9
}

/// Evaluates whether `unit` actively balks at an ordered `AssaultCharge` (ADR 0024 §4).
/// Any `Shaken` soldier still refuses `AssaultCharge` (ADR 0015 §8 / ADR 0021 §7), and emits an
/// active `BalkedCharge` event when without leader in voice range or under heavy suppression `>= 45`.
#[inline]
pub(crate) fn charge_balk_event(unit: &Unit, leader_in_voice: bool) -> (bool, bool) {
    let Some(m) = &unit.morale else {
        return (false, false);
    };
    if m.kind() != MoraleStateKind::Shaken {
        return (false, false);
    }
    let active_balk = !leader_in_voice || m.suppression >= BALKED_CHARGE_SUPPRESSION - 1e-9;
    (true, active_balk)
}

/// Per-tick probability matching `BROKE_DISCIPLINE_PROB_PER_SECOND` (`25%/s`) at fixed `STEP`.
#[inline]
pub(crate) fn broke_discipline_tick_prob() -> f64 {
    1.0 - (1.0 - BROKE_DISCIPLINE_PROB_PER_SECOND).powf(STEP)
}

/// Bounded deduplicated event ledger for compliance and contingency notices.
#[derive(Default)]
pub(crate) struct EventLog {
    compliance: Vec<ComplianceEvent>,
    contingencies: Vec<ContingencyEvent>,
    last_dedup: Vec<(Option<u32>, ComplianceEventKind, u32)>,
}

impl EventLog {
    /// Records a compliance event if `(group_id, kind)` has not fired within the 5 s dedup window.
    /// Returns `true` when the event was newly recorded (for delayed Commander POV forwarding).
    pub(crate) fn push_compliance(&mut self, event: ComplianceEvent) -> bool {
        let dedup_ticks = (DEDUP_WINDOW_SECONDS / STEP).round() as u32;
        if let Some(entry) = self
            .last_dedup
            .iter_mut()
            .find(|(gid, k, _)| *gid == event.group_id && *k == event.kind)
        {
            if event.tick.saturating_sub(entry.2) < dedup_ticks {
                return false;
            }
            entry.2 = event.tick;
        } else {
            self.last_dedup
                .push((event.group_id, event.kind, event.tick));
        }
        self.compliance.push(event);
        if self.compliance.len() > MAX_RECENT_COMPLIANCE {
            let excess = self.compliance.len() - MAX_RECENT_COMPLIANCE;
            self.compliance.drain(..excess);
        }
        true
    }

    pub(crate) fn push_contingency(&mut self, event: ContingencyEvent) {
        self.contingencies.push(event);
        if self.contingencies.len() > MAX_RECENT_CONTINGENCIES {
            let excess = self.contingencies.len() - MAX_RECENT_CONTINGENCIES;
            self.contingencies.drain(..excess);
        }
    }

    pub(crate) fn compliance(&self) -> &[ComplianceEvent] {
        &self.compliance
    }

    pub(crate) fn contingencies(&self) -> &[ContingencyEvent] {
        &self.contingencies
    }
}

/// Bounded delayed-report queue used by `CommanderIntel` for Commander POV event delivery.
pub(crate) struct DelayedEventQueue<T> {
    pending: Vec<(T, u32)>,
    delivered: Vec<T>,
}

impl<T> Default for DelayedEventQueue<T> {
    fn default() -> Self {
        Self {
            pending: Vec::new(),
            delivered: Vec::new(),
        }
    }
}

impl<T> DelayedEventQueue<T> {
    pub(crate) fn push(
        &mut self,
        event: T,
        sender: Option<&Unit>,
        commander: Option<&Unit>,
        terrain: crate::terrain::Terrain<'_>,
        tick: u32,
    ) {
        let dt = report_deliver_tick(sender, commander, terrain, tick);
        if dt <= tick {
            self.delivered.push(event);
            trim_oldest(&mut self.delivered, MAX_RECENT_COMPLIANCE);
        } else {
            self.pending.push((event, dt));
        }
    }

    pub(crate) fn flush(&mut self, tick: u32) {
        if self.pending.is_empty() {
            return;
        }
        let mut keep = Vec::with_capacity(self.pending.len());
        for (ev, dt) in self.pending.drain(..) {
            if dt <= tick {
                self.delivered.push(ev);
            } else {
                keep.push((ev, dt));
            }
        }
        self.pending = keep;
        trim_oldest(&mut self.delivered, MAX_RECENT_COMPLIANCE);
    }

    pub(crate) fn delivered(&self) -> &[T] {
        &self.delivered
    }
}

fn trim_oldest<T>(items: &mut Vec<T>, cap: usize) {
    if items.len() > cap {
        let excess = items.len() - cap;
        items.drain(..excess);
    }
}

fn report_deliver_tick(
    sender: Option<&Unit>,
    commander: Option<&Unit>,
    terrain: crate::terrain::Terrain<'_>,
    tick: u32,
) -> u32 {
    let (Some(s), Some(cmd)) = (sender, commander) else {
        return tick;
    };
    if s.placement.id == cmd.placement.id {
        return tick;
    }
    let dist = s.nav.position.distance(cmd.nav.position);
    let voice_r = noise::effective_voice_range(s, cmd);
    if dist <= voice_r + 1e-9 {
        let ticks = (s.def.report_delay_seconds / STEP).round().max(1.0) as u32;
        tick.saturating_add(ticks)
    } else {
        let delay = super::transport::compute_delivery_ticks(s, cmd, None, terrain).0;
        tick.saturating_add(delay)
    }
}
