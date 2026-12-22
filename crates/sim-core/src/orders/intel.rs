//! Commander POV delayed squad report pipeline (ADR 0021 §8).
//!
//! Invariants:
//! - Reads ONLY each friendly squad acting leader's own stored `PerceptionMemory` (`threats_slice`)
//!   and objective observations — never unseen enemies' live positions.
//! - Uses the same `transport::compute_delivery_ticks` running-speed messenger delay as outgoing
//!   orders, plus voice-range `report_delay_seconds` for squads within attenuated voice range.
//! - Stores delivered reports with `COMMANDER_REPORT_RETENTION_SECONDS` (90 s) separately from
//!   soldiers' 10 s tactical memory so 150 m (~50 s) messengers arrive unexpired.

use super::{
    compliance::{report_deliver_tick, DelayedEventQueue},
    friendly::FriendlyReports,
    transport,
};
use crate::{
    definitions::STEP,
    morale::noise,
    objectives::{ObjectiveSight, ObjectiveSystem},
    terrain::Terrain,
    types::*,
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

#[cfg(test)]
#[path = "objective_report_tests.rs"]
mod objective_report_tests;

#[derive(Clone, Copy, Debug)]
struct PendingObjectiveReport {
    zone_id: u32,
    sight: ObjectiveSight,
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
    delivered_objective_owners: Vec<(u32, ObjectiveSight)>,
    contingencies: DelayedEventQueue<ContingencyEvent>,
    compliance: DelayedEventQueue<ComplianceEvent>,
    undelivered: DelayedEventQueue<UndeliveredOrder>,
    pub(super) friendly: FriendlyReports,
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
            .map(|z| {
                (
                    z.id,
                    ObjectiveSight {
                        owner: z.initial_owner,
                        capture_tick: 0,
                    },
                )
            })
            .collect();
        Self {
            trackers,
            pending_contacts: Vec::new(),
            delivered_contacts: BTreeMap::new(),
            pending_objectives: Vec::new(),
            delivered_objective_owners,
            contingencies: DelayedEventQueue::default(),
            compliance: DelayedEventQueue::default(),
            undelivered: DelayedEventQueue::default(),
            friendly: FriendlyReports::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn contact_on_its_way(&self) -> bool {
        !self.pending_contacts.is_empty()
    }

    /// Delivers matured reports, expires stale commander intel (> 90 s), and dispatches new
    /// squad reports back to `commander_idx` on first contact, heavy loss, or every 15 s.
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

        self.deliver_objectives(tick);
        self.contingencies.flush(tick);
        self.compliance.flush(tick);
        self.undelivered.flush(tick);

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
                super::hierarchy::combat_effective_own_leader(scenario, units, tracker.group_id)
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
            let obj_changes: Vec<_> = objectives
                .group_sights(tracker.group_id)
                .filter(|&(zone_id, sight)| {
                    sight.capture_tick > 0
                        && self.delivered_objective_owners.iter().any(|&(id, known)| {
                            id == zone_id && sight.capture_tick > known.capture_tick
                        })
                        && !self.pending_objectives.iter().any(|p| {
                            p.zone_id == zone_id && p.sight.capture_tick >= sight.capture_tick
                        })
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
                    position: t.judged,
                    observed_tick: t.tick,
                    hops: t.hops + 1,
                    error_radius: t.error_radius
                        + crate::definitions::TUNING.contact_report_error_per_hop,
                    deliver_tick,
                });
            }

            for (zone_id, sight) in obj_changes {
                self.pending_objectives.push(PendingObjectiveReport {
                    zone_id,
                    sight,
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

    fn deliver_objectives(&mut self, tick: u32) {
        // Deliver matured objective owner reports.
        let mut keep_obj = 0usize;
        for i in 0..self.pending_objectives.len() {
            let item = self.pending_objectives[i];
            if item.deliver_tick <= tick {
                self.confirm_objective(item.zone_id, item.sight);
            } else {
                self.pending_objectives[keep_obj] = item;
                keep_obj += 1;
            }
        }
        self.pending_objectives.truncate(keep_obj);
    }

    /// Last delivered owner for objective zone `zone_id` under Commander POV.
    pub(crate) fn known_objective_owner(&self, zone_id: u32) -> Option<Option<u32>> {
        self.delivered_objective_owners
            .iter()
            .find(|(zid, _)| *zid == zone_id)
            .map(|&(_, sight)| sight.owner)
    }

    pub(crate) fn confirmed_capture_tick(&self, zone_id: u32) -> u32 {
        self.delivered_objective_owners
            .iter()
            .find(|(id, _)| *id == zone_id)
            .map_or(0, |(_, s)| s.capture_tick)
    }

    /// Direct sight and arriving runners share one freshness check.
    pub(crate) fn confirm_objective(&mut self, zone_id: u32, sight: ObjectiveSight) {
        if let Some((_, known)) = self
            .delivered_objective_owners
            .iter_mut()
            .find(|(zid, _)| *zid == zone_id)
        {
            if sight.capture_tick > known.capture_tick {
                *known = sight;
            }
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

    /// Order `seq` found nobody fit to take it at `place`; the word reaches `commander` from there.
    pub(crate) fn queue_undelivered_report(
        &mut self,
        seq: u32,
        group_id: Option<u32>,
        place: Option<&Unit>,
        commander: Option<&Unit>,
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        let event = UndeliveredOrder {
            tick: report_deliver_tick(place, commander, terrain, tick),
            seq,
            group_id,
        };
        self.undelivered
            .push(event, place, commander, terrain, tick);
    }

    pub(crate) fn reported_undelivered(&self) -> &[UndeliveredOrder] {
        self.undelivered.delivered()
    }

    pub(crate) fn delivered_contingencies(&self) -> &[ContingencyEvent] {
        self.contingencies.delivered()
    }

    pub(crate) fn delivered_compliance(&self) -> &[ComplianceEvent] {
        self.compliance.delivered()
    }
}
