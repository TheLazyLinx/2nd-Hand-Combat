//! Commander POV delayed squad report pipeline (ADR 0021 §8).
//!
//! Invariants:
//! - Reads ONLY each friendly squad acting leader's own stored `PerceptionMemory` (`threats_slice`)
//!   and objective observations — never unseen enemies' live positions.
//! - Uses the same `transport::compute_delivery_ticks` running-speed messenger delay as outgoing
//!   orders, plus voice-range `report_delay_seconds` for squads within attenuated voice range.
//! - Stores delivered reports with `COMMANDER_REPORT_RETENTION_SECONDS` (90 s) separately from
//!   soldiers' 10 s tactical memory so 150 m (~50 s) messengers arrive unexpired.

use super::{compliance::DelayedEventQueue, transport};
use crate::{
    definitions::STEP, morale::noise, objectives::ObjectiveSystem, terrain::Terrain, types::*,
    unit::Unit,
};
use std::collections::BTreeMap;

pub(crate) const COMMANDER_REPORT_INTERVAL_SECONDS: f64 = 15.0;
pub(crate) const COMMANDER_REPORT_RETENTION_SECONDS: f64 = 90.0;
const MAX_PENDING_REPORTS: usize = 256;

#[derive(Clone, Copy, Debug)]
struct PendingContactReport {
    enemy_id: u32,
    faction: u32,
    position: Point,
    observed_tick: u32,
    hops: u32,
    error_radius: f64,
    deliver_tick: u32,
}

#[derive(Clone, Copy, Debug)]
struct DeliveredContactReport {
    enemy_id: u32,
    faction: u32,
    position: Point,
    observed_tick: u32,
    delivered_tick: u32,
    hops: u32,
    error_radius: f64,
}

#[derive(Clone, Copy, Debug)]
struct PendingObjectiveReport {
    zone_id: u32,
    owner: Option<u32>,
    deliver_tick: u32,
}

#[derive(Clone, Debug)]
struct SquadReportTracker {
    group_id: u32,
    last_report_tick: Option<u32>,
    last_freshest_observed: u32,
    last_effective_count: usize,
    had_contact: bool,
}

#[derive(Default)]
pub(crate) struct CommanderIntel {
    trackers: Vec<SquadReportTracker>,
    pending_contacts: Vec<PendingContactReport>,
    delivered_contacts: BTreeMap<u32, DeliveredContactReport>,
    pending_objectives: Vec<PendingObjectiveReport>,
    delivered_objective_owners: Vec<(u32, Option<u32>)>,
    contingencies: DelayedEventQueue<ContingencyEvent>,
    compliance: DelayedEventQueue<ComplianceEvent>,
}

impl CommanderIntel {
    pub(crate) fn new(scenario: &Scenario, units: &[Unit], player_faction: u32) -> Self {
        let mut trackers: Vec<SquadReportTracker> = scenario
            .groups
            .iter()
            .filter(|g| g.faction == player_faction)
            .map(|g| {
                let effective = units
                    .iter()
                    .filter(|u| u.placement.group == Some(g.id) && u.is_combat_effective())
                    .count();
                SquadReportTracker {
                    group_id: g.id,
                    last_report_tick: None,
                    last_freshest_observed: 0,
                    last_effective_count: effective,
                    had_contact: false,
                }
            })
            .collect();
        trackers.sort_by_key(|t| t.group_id);
        let delivered_objective_owners = scenario
            .objective_zones
            .iter()
            .map(|z| (z.id, z.initial_owner))
            .collect();
        Self {
            trackers,
            pending_contacts: Vec::new(),
            delivered_contacts: BTreeMap::new(),
            pending_objectives: Vec::new(),
            delivered_objective_owners,
            contingencies: DelayedEventQueue::default(),
            compliance: DelayedEventQueue::default(),
        }
    }

    /// Delivers matured reports, expires stale commander intel (> 90 s), and dispatches new
    /// squad reports back to `commander_idx` on first contact, heavy loss, or every 15 s.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        scenario: &Scenario,
        units: &[Unit],
        commander_idx: Option<usize>,
        objectives: &ObjectiveSystem,
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        let retention_ticks = (COMMANDER_REPORT_RETENTION_SECONDS / STEP).round() as u32;
        self.delivered_contacts
            .retain(|_, r| tick.saturating_sub(r.delivered_tick) <= retention_ticks);

        // Deliver matured contact reports.
        let mut keep = 0usize;
        for i in 0..self.pending_contacts.len() {
            let item = self.pending_contacts[i];
            if item.deliver_tick <= tick {
                let replace = match self.delivered_contacts.get(&item.enemy_id) {
                    None => true,
                    Some(prev) => {
                        item.observed_tick > prev.observed_tick
                            || (item.observed_tick == prev.observed_tick && item.hops < prev.hops)
                    }
                };
                if replace {
                    self.delivered_contacts.insert(
                        item.enemy_id,
                        DeliveredContactReport {
                            enemy_id: item.enemy_id,
                            faction: item.faction,
                            position: item.position,
                            observed_tick: item.observed_tick,
                            delivered_tick: tick,
                            hops: item.hops,
                            error_radius: item.error_radius,
                        },
                    );
                }
            } else {
                self.pending_contacts[keep] = item;
                keep += 1;
            }
        }
        self.pending_contacts.truncate(keep);

        // Deliver matured objective owner reports.
        let mut keep_obj = 0usize;
        for i in 0..self.pending_objectives.len() {
            let item = self.pending_objectives[i];
            if item.deliver_tick <= tick {
                if let Some((_, owner)) = self
                    .delivered_objective_owners
                    .iter_mut()
                    .find(|(zid, _)| *zid == item.zone_id)
                {
                    *owner = item.owner;
                }
            } else {
                self.pending_objectives[keep_obj] = item;
                keep_obj += 1;
            }
        }
        self.pending_objectives.truncate(keep_obj);
        self.contingencies.flush(tick);
        self.compliance.flush(tick);

        let Some(cmd_idx) = commander_idx else {
            return;
        };
        let commander = &units[cmd_idx];
        if !commander.can_act() {
            return;
        }
        let interval_ticks = (COMMANDER_REPORT_INTERVAL_SECONDS / STEP).round() as u32;

        for tracker in &mut self.trackers {
            let Some(leader_id) =
                crate::groups::acting_leader(&scenario.groups, units, tracker.group_id)
            else {
                continue;
            };
            let Ok(leader_idx) = units.binary_search_by_key(&leader_id, |u| u.placement.id) else {
                continue;
            };
            if leader_idx == cmd_idx {
                continue;
            }
            let leader = &units[leader_idx];
            if !leader.is_combat_effective() {
                continue;
            }
            let effective_now = units
                .iter()
                .filter(|u| u.placement.group == Some(tracker.group_id) && u.is_combat_effective())
                .count();
            let threats = leader.perception.threats_slice();
            let freshest = threats.iter().map(|t| t.tick).max().unwrap_or(0);
            let has_threats = !threats.is_empty();
            let first_contact = has_threats && !tracker.had_contact;
            let heavy_loss = tracker.last_effective_count >= 2
                && effective_now * 4 <= tracker.last_effective_count * 3;
            let interval_due = tracker
                .last_report_tick
                .is_none_or(|t0| tick.saturating_sub(t0) >= interval_ticks);
            let has_fresher = has_threats && freshest > tracker.last_freshest_observed;
            let obj_changes: Vec<(u32, Option<u32>)> = objectives
                .group_known_owners(tracker.group_id)
                .into_iter()
                .filter(|&(zone_id, known_owner)| {
                    let current_known = self
                        .delivered_objective_owners
                        .iter()
                        .find(|(zid, _)| *zid == zone_id)
                        .and_then(|&(_, o)| o);
                    let already_pending = self
                        .pending_objectives
                        .iter()
                        .any(|p| p.zone_id == zone_id && p.owner == known_owner);
                    known_owner != current_known && !already_pending
                })
                .collect();
            let has_obj_update = !obj_changes.is_empty();

            if !(first_contact || heavy_loss || has_obj_update || (interval_due && has_fresher)) {
                continue;
            }

            tracker.had_contact |= has_threats;
            tracker.last_report_tick = Some(tick);
            tracker.last_freshest_observed = tracker.last_freshest_observed.max(freshest);
            tracker.last_effective_count = effective_now;

            let dist = leader.nav.position.distance(commander.nav.position);
            let voice_r = noise::effective_voice_range(leader, commander);
            let delay_ticks = if dist <= voice_r + 1e-9 {
                (leader.def.report_delay_seconds / STEP).round().max(1.0) as u32
            } else {
                transport::compute_delivery_ticks(leader, commander, None, terrain).0
            };
            let deliver_tick = tick.saturating_add(delay_ticks);

            for t in threats {
                if self.pending_contacts.len() >= MAX_PENDING_REPORTS {
                    break;
                }
                self.pending_contacts.push(PendingContactReport {
                    enemy_id: t.id,
                    faction: t.faction,
                    position: t.position,
                    observed_tick: t.tick,
                    hops: t.hops + 1,
                    error_radius: t.error_radius
                        + crate::definitions::TUNING.contact_report_error_per_hop,
                    deliver_tick,
                });
            }

            for (zone_id, known_owner) in obj_changes {
                self.pending_objectives.push(PendingObjectiveReport {
                    zone_id,
                    owner: known_owner,
                    deliver_tick,
                });
            }
        }
    }

    /// Delivered delayed contacts for `Viewer::Commander` (`currently_seen = false`).
    pub(crate) fn viewer_contacts(&self, tick: u32) -> Vec<ViewerContact> {
        self.delivered_contacts
            .values()
            .map(|r| ViewerContact {
                enemy_id: r.enemy_id,
                faction: r.faction,
                position: r.position,
                source: ContactSource::Reported,
                currently_seen: false,
                observed_tick: r.observed_tick,
                age_seconds: tick.saturating_sub(r.observed_tick) as f64 * STEP,
                hops: r.hops,
                error_radius: r.error_radius,
            })
            .collect()
    }

    /// Last delivered owner for objective zone `zone_id` under Commander POV.
    pub(crate) fn known_objective_owner(&self, zone_id: u32) -> Option<Option<u32>> {
        self.delivered_objective_owners
            .iter()
            .find(|(zid, _)| *zid == zone_id)
            .map(|&(_, owner)| owner)
    }

    /// Directly records an objective owner observed by the commander themselves.
    pub(crate) fn record_commander_objective_sight(&mut self, zone_id: u32, owner: Option<u32>) {
        if let Some((_, known)) = self
            .delivered_objective_owners
            .iter_mut()
            .find(|(zid, _)| *zid == zone_id)
        {
            *known = owner;
        }
    }

    pub(crate) fn queue_contingency_report(
        &mut self,
        event: ContingencyEvent,
        sender: Option<&Unit>,
        commander: Option<&Unit>,
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        self.contingencies
            .push(event, sender, commander, terrain, tick);
    }

    pub(crate) fn queue_compliance_report(
        &mut self,
        event: ComplianceEvent,
        sender: Option<&Unit>,
        commander: Option<&Unit>,
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        self.compliance
            .push(event, sender, commander, terrain, tick);
    }

    pub(crate) fn delivered_contingencies(&self) -> &[ContingencyEvent] {
        self.contingencies.delivered()
    }

    pub(crate) fn delivered_compliance(&self) -> &[ComplianceEvent] {
        self.compliance.delivered()
    }
}
