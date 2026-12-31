//! Active soldier disobedience compliance rules & bounded deduplicated event log (ADR 0024 §4).
//!
//! Disobedience is logical (2026-12-05 amendment): a soldier never disobeys in a way that takes
//! him out of cover, refuses orders that would, and under fire grows careless about friendlies.
//! Rules, strictly from local/perceived soldier state:
//! - `RefusedDangerCloseFire` / `FiredDespiteFriendlies`: ordered beaten-zone fire with a known
//!   friendly in zone or corridor is withheld, unless a stressed soldier fails a seeded roll and
//!   fires anyway (`danger_close_fires`).
//! - `BalkedCharge`: `AssaultCharge` refused by a `Shaken` soldier without leader in voice range,
//!   or by a `Pinned` soldier in cover who is also `Shaken` or loses his per-order roll
//!   (`orders/pinned.rs`).
//! - `RefusedAdvance`: `MoveAdvance` refused by a `Pinned` soldier in cover who loses his roll.
//! - `UnauthorizedFallback`: a `Pinned` soldier in the open who loses his roll crawls to cover
//!   instead of obeying `Hold` / `MoveAdvance` / `AssaultCharge`; or a leaderless `Shaken` +
//!   `LightlyWounded` soldier ignores `Hold` (deterministic).
//! - `BrokeFireDiscipline`: `Volley` soldier waiting on volley window while `Shaken` or `Pinned`
//!   (`suppression >= 40`) with a seen hostile `<= 40 m` pops an early shot (25%/s seeded roll).
//!
//! Invariant: zero unseen-enemy reads; calm soldiers draw no RNG; `ComplianceLog` deduplicates per
//! `(group_id, kind)` over a 5 s cooldown window and caps retained entries at 32.

use crate::{
    command::hears, definitions::STEP, dispersion, morale::MoraleState, types::*, unit::Unit,
};

/// Suppression at or below which a soldier never fires danger-close against orders.
pub(crate) const DANGER_CLOSE_CALM_SUPPRESSION: f64 = 20.0;
/// Per-second chance of firing danger-close anyway at full stress (suppression `100`).
pub(crate) const DANGER_CLOSE_MAX_RATE_PER_SECOND: f64 = 0.5;
/// Suppression threshold for breaking `Volley` fire discipline (ADR 0024 §4).
pub(crate) const BROKE_DISCIPLINE_SUPPRESSION: f64 = 40.0;
/// Maximum distance (m) to a directly visible enemy for breaking `Volley` fire discipline.
pub(crate) const BROKE_DISCIPLINE_ENEMY_RANGE_M: f64 = 40.0;
/// Annualized per-second probability (`25%/s`, ADR 0024 Q2) of breaking `Volley` fire discipline.
pub(crate) const BROKE_DISCIPLINE_PROB_PER_SECOND: f64 = 0.25;

const DEDUP_WINDOW_SECONDS: f64 = 5.0;
const MAX_RECENT_COMPLIANCE: usize = 32;
const MAX_RECENT_CONTINGENCIES: usize = 32;
const MAX_RECENT_STEP_REPORTS: usize = 64;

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
                if leader.is_combat_effective() && hears(unit, leader) {
                    return true;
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
            if cmd.placement.faction == unit.placement.faction
                && cmd.is_combat_effective()
                && hears(unit, cmd)
            {
                return true;
            }
        }
    }
    false
}

/// Evaluates whether a `Shaken` soldier actively disobeys an ordered `Hold` with
/// `UnauthorizedFallback` (ADR 0024 §4): `LightlyWounded` + no leader in voice range.
#[inline]
pub(crate) fn should_unauthorized_fallback(unit: &Unit, leader_in_voice: bool) -> bool {
    !leader_in_voice
        && unit.injury() == InjuryState::LightlyWounded
        && unit
            .morale
            .as_ref()
            .is_some_and(|m| m.kind() == MoraleStateKind::Shaken)
}

/// True when this soldier's nerve is too low to charge, pinned or not (ADR 0014, amendment of 30
/// December 2026).
#[inline]
pub(crate) fn too_shaken_to_charge(unit: &Unit) -> bool {
    unit.morale
        .as_ref()
        .is_some_and(|m| m.band.too_shaken_to_charge())
}

/// Evaluates whether a `Shaken` soldier balks at an ordered `AssaultCharge` (ADR 0024 §4).
/// Any `Shaken` soldier refuses `AssaultCharge` (ADR 0015 §8 / ADR 0021 §7), and emits an active
/// `BalkedCharge` event when without leader in voice range. Returns `(refuses, active)`.
#[inline]
pub(crate) fn charge_balk_event(unit: &Unit, leader_in_voice: bool) -> (bool, bool) {
    let refuses = too_shaken_to_charge(unit);
    (refuses, refuses && !leader_in_voice)
}

/// True when this soldier's morale lets him pop an unauthorized early `Volley` shot:
/// `Shaken` or `Pinned` (firing never leaves cover) with suppression `>= 40`.
#[inline]
pub(crate) fn may_break_fire_discipline(m: &MoraleState) -> bool {
    matches!(m.kind(), MoraleStateKind::Shaken | MoraleStateKind::Pinned)
        && m.suppression >= BROKE_DISCIPLINE_SUPPRESSION - 1e-9
}

/// Seeded roll: does a soldier withheld from ordered beaten-zone fire by a known friendly fire
/// anyway? Chance per second `= 50% × clamp((suppression − 20) / 80, 0, 1)`. Calm soldiers
/// (`suppression <= 20`, or no morale model) refuse without drawing from `rng`.
pub(crate) fn danger_close_fires(unit: &Unit, rng: &mut u64) -> bool {
    let suppression = unit.morale.as_ref().map_or(0.0, |m| m.suppression);
    let stress = ((suppression - DANGER_CLOSE_CALM_SUPPRESSION)
        / (100.0 - DANGER_CLOSE_CALM_SUPPRESSION))
        .clamp(0.0, 1.0);
    if stress <= 0.0 {
        return false;
    }
    let tick_prob = 1.0 - (1.0 - DANGER_CLOSE_MAX_RATE_PER_SECOND * stress).powf(STEP);
    dispersion::next_uniform(rng) < tick_prob
}

/// Per-tick probability matching `BROKE_DISCIPLINE_PROB_PER_SECOND` (`25%/s`) at fixed `STEP`.
#[inline]
pub(crate) fn broke_discipline_tick_prob() -> f64 {
    1.0 - (1.0 - BROKE_DISCIPLINE_PROB_PER_SECOND).powf(STEP)
}

/// Resolves a `DangerCloseFire` proposal with the seeded stress roll: a stressed soldier fires
/// anyway (`FiredDespiteFriendlies`), otherwise he refuses (`RefusedDangerCloseFire`). Every other
/// action passes through unchanged.
pub(crate) fn resolve_danger_close(
    action: Option<crate::item_actions::Action>,
    unit_idx: usize,
    unit: &Unit,
    rng: &mut u64,
    events: &mut Vec<(usize, ComplianceEventKind)>,
) -> Option<crate::item_actions::Action> {
    use crate::item_actions::Action;
    let Some(Action::DangerCloseFire {
        entry_id,
        target,
        moving_multiplier,
        weapon,
        aim_seconds,
    }) = action
    else {
        return action;
    };
    if !danger_close_fires(unit, rng) {
        events.push((unit_idx, ComplianceEventKind::RefusedDangerCloseFire));
        return None;
    }
    events.push((unit_idx, ComplianceEventKind::FiredDespiteFriendlies));
    Some(Action::Fire {
        entry_id,
        target,
        moving_multiplier,
        weapon,
        degraded_self_defense: false,
        aim_seconds,
    })
}

/// Bounded event ledger: compliance (deduplicated), contingency, squad nerve and handover notices.
#[derive(Default)]
pub(crate) struct EventLog {
    compliance: Vec<ComplianceEvent>,
    contingencies: Vec<ContingencyEvent>,
    step_reports: Vec<StepReport>,
    squad_nerve: Vec<SquadNerveEvent>,
    handovers: Vec<HandoverEvent>,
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

    pub(crate) fn push_squad_nerve(&mut self, event: SquadNerveEvent) {
        self.squad_nerve.push(event);
        trim_oldest(&mut self.squad_nerve, MAX_RECENT_COMPLIANCE);
    }

    pub(crate) fn squad_nerve(&self) -> &[SquadNerveEvent] {
        &self.squad_nerve
    }

    /// Keeps every change of commander, the newest last, as far back as the log goes.
    pub(crate) fn push_handover(&mut self, event: HandoverEvent) {
        self.handovers.push(event);
        trim_oldest(&mut self.handovers, MAX_RECENT_COMPLIANCE);
    }

    pub(crate) fn handovers(&self) -> &[HandoverEvent] {
        &self.handovers
    }

    pub(crate) fn push_step_report(&mut self, report: StepReport) {
        self.step_reports.push(report);
        trim_oldest(&mut self.step_reports, MAX_RECENT_STEP_REPORTS);
    }

    pub(crate) fn step_reports(&self) -> &[StepReport] {
        &self.step_reports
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

/// The tick a report sent by `sender` at `tick` reaches `commander`: `report_delay_seconds`
/// within attenuated voice range, otherwise a runner (distance over running speed; terrain is
/// not read yet, as for orders).
pub(super) fn report_deliver_tick(
    sender: Option<&Unit>,
    commander: Option<&Unit>,
    _terrain: crate::terrain::Terrain<'_>,
    tick: u32,
) -> u32 {
    let (Some(s), Some(cmd)) = (sender, commander) else {
        return tick;
    };
    if s.placement.id == cmd.placement.id {
        return tick;
    }
    let delay = super::transport::report_delay_ticks(
        s.nav.position.distance(cmd.nav.position),
        hears(s, cmd),
        s.def.report_delay_seconds,
    );
    tick.saturating_add(delay)
}
