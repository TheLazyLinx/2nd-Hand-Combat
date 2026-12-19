//! A soldier's contact memory (ADR 0011): his own sightings and relayed reports of enemies, the
//! primary threat, and the current target.
//!
//! Invariant: `threats` is one canonical list sorted by enemy ID, holding only what the soldier
//! saw or was told, never an unseen enemy's live position. Own `Seen` sightings supersede reports
//! of the same or older observation.

use super::Body;
use crate::{definitions::TUNING, types::*};

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreatInfo {
    pub position: Point,
    pub body: Body,
}

/// One contact relayed by voice (ADR 0011): what the sender remembered of one enemy, blurred by
/// `error_radius` over `hops` relays.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactReport {
    pub enemy_id: u32,
    pub enemy_faction: u32,
    pub position: Point,
    pub body: Body,
    pub observed_tick: u32,
    pub hops: u32,
    pub error_radius: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreatMemory {
    pub id: u32,
    pub faction: u32,
    /// Where he saw the man, or where a report placed him. Morale, cover and decisions read it.
    pub position: Point,
    /// Where he judges the man to be: `position` moved along his line of sight to his estimated
    /// range (`recognition.rs`, ADR 0030 §3). Suspected-area fire, his reports and the contact
    /// display use it; for a report it equals `position`.
    pub judged: Point,
    pub body: Body,
    /// Simulation tick when the original observer saw this enemy.
    pub tick: u32,
    pub source: ContactSource,
    pub hops: u32,
    pub error_radius: f64,
    pub investigated: bool,
    /// Where an investigation found this contact unreachable. A later report within
    /// `TUNING.search.unreachable_rearm_m` of it keeps the memory investigated.
    pub unreachable_at: Option<Point>,
}

impl ThreatMemory {
    /// New information about this contact: it may be investigated again.
    fn rearm(&mut self) {
        self.investigated = false;
        self.unreachable_at = None;
    }
}

#[derive(Clone, Default)]
pub(crate) struct PerceptionMemory {
    pub target: Option<u32>,
    primary_id: Option<u32>,
    threats: Vec<ThreatMemory>,
    pub last_contact: u32,
    /// Spotting range of binoculars he has up this tick, else `0.0`; set once a tick before sight
    /// by `optics::update` (ADR 0028).
    pub optics_range: f64,
    /// His freshest cue: a far man he detected but has not identified (`recognition.rs`). His own,
    /// never shared, shown, or remembered as a threat; set after each sight pass.
    pub cue: Option<crate::recognition::Cue>,
}

impl PerceptionMemory {
    /// Updates remembered threats from current-tick observations, expires stale entries,
    /// and updates `target`, `primary_id`, and `last_contact`.
    /// Each contact carries its own `observed_tick`: held far-tier observations preserve their
    /// original sampled tick/position instead of refreshing memory with unseen movement.
    /// Returns `true` when the primary visible target changed.
    pub(crate) fn update_observations(
        &mut self,
        tick: u32,
        contacts: &[(u32, u32, Point, Body, u32)],
    ) -> bool {
        if let Some(freshest) = contacts.iter().map(|c| c.4).max() {
            self.last_contact = self.last_contact.max(freshest);
        }
        let previous_target = self.target;
        self.threats
            .retain(|memory| tick.saturating_sub(memory.tick) <= TUNING.memory_expiry_ticks);
        for &(id, faction, position, body, observed_tick) in contacts {
            if tick.saturating_sub(observed_tick) > TUNING.memory_expiry_ticks {
                continue;
            }
            if let Some(memory) = self.threats.iter_mut().find(|memory| memory.id == id) {
                if observed_tick > memory.tick
                    || (observed_tick == memory.tick && memory.source != ContactSource::Seen)
                {
                    memory.faction = faction;
                    memory.position = position;
                    memory.judged = position;
                    memory.body = body;
                    memory.tick = observed_tick;
                    memory.source = ContactSource::Seen;
                    memory.hops = 0;
                    memory.error_radius = 0.0;
                    memory.rearm();
                }
            } else {
                self.threats.push(ThreatMemory {
                    id,
                    faction,
                    position,
                    judged: position,
                    body,
                    tick: observed_tick,
                    source: ContactSource::Seen,
                    hops: 0,
                    error_radius: 0.0,
                    investigated: false,
                    unreachable_at: None,
                });
            }
        }
        self.threats.sort_by_key(|memory| memory.id);
        if let Some(&(id, _, _, _, _)) = contacts.first() {
            self.target = Some(id);
            self.primary_id = Some(id);
            previous_target != Some(id)
        } else {
            self.target = None;
            if self
                .primary_id
                .is_some_and(|id| !self.threats.iter().any(|memory| memory.id == id))
            {
                self.primary_id = None;
            }
            previous_target.is_some()
        }
    }

    pub(crate) fn primary(&self) -> Option<&ThreatMemory> {
        let id = self.primary_id?;
        self.threats.iter().find(|memory| memory.id == id)
    }

    pub(crate) fn mark_primary_investigated(&mut self) {
        if let Some(memory) = self.primary_mut() {
            memory.investigated = true;
        }
    }

    /// Marks the primary contact investigated because no search could reach a spot observing it,
    /// remembering where it was so near-identical reports do not re-arm it.
    pub(crate) fn mark_primary_unreachable(&mut self) {
        if let Some(memory) = self.primary_mut() {
            memory.investigated = true;
            memory.unreachable_at = Some(memory.position);
        }
    }

    /// Records where he judges a man he saw this tick to be (`ThreatMemory::judged`).
    pub(crate) fn judge(&mut self, id: u32, observed_tick: u32, judged: Point) {
        if let Some(memory) = self
            .threats
            .iter_mut()
            .find(|m| m.id == id && m.tick == observed_tick && m.source == ContactSource::Seen)
        {
            memory.judged = judged;
        }
    }

    fn primary_mut(&mut self) -> Option<&mut ThreatMemory> {
        let id = self.primary_id?;
        self.threats.iter_mut().find(|memory| memory.id == id)
    }

    pub(crate) fn fill_threats(&self, out: &mut Vec<ThreatInfo>) {
        out.clear();
        out.extend(self.threats.iter().map(|memory| ThreatInfo {
            position: memory.position,
            body: memory.body,
        }));
    }

    /// Incorporates a shared contact report (ADR 0011).
    /// - Expired reports (`current_tick - observed_tick > memory_expiry_ticks`) are discarded.
    /// - Own `Seen` sightings always supersede reports of the same or older `observed_tick`.
    /// - Among reports, strictly newer `observed_tick` wins, breaking ties by lower `hops`.
    /// - Returns `true` when the report should wake tactical decisions.
    pub(crate) fn receive_report(&mut self, current_tick: u32, report: &ContactReport) -> bool {
        if current_tick.saturating_sub(report.observed_tick) > TUNING.memory_expiry_ticks {
            return false;
        }
        if let Some(memory) = self.threats.iter_mut().find(|m| m.id == report.enemy_id) {
            if memory.source == ContactSource::Seen && memory.tick >= report.observed_tick {
                return false;
            }
            if memory.source == ContactSource::Reported
                && (memory.tick > report.observed_tick
                    || (memory.tick == report.observed_tick && memory.hops <= report.hops))
            {
                return false;
            }
            memory.faction = report.enemy_faction;
            memory.position = report.position;
            memory.judged = report.position;
            memory.body = report.body;
            memory.tick = report.observed_tick;
            memory.source = ContactSource::Reported;
            memory.hops = report.hops;
            memory.error_radius = report.error_radius;
            // A report near the spot already found unreachable is the same, jittered contact.
            let same_unreachable_spot = memory.unreachable_at.is_some_and(|spot| {
                spot.distance(report.position) <= TUNING.search.unreachable_rearm_m
            });
            if !same_unreachable_spot {
                memory.rearm();
            }
        } else {
            self.threats.push(ThreatMemory {
                id: report.enemy_id,
                faction: report.enemy_faction,
                position: report.position,
                judged: report.position,
                body: report.body,
                tick: report.observed_tick,
                source: ContactSource::Reported,
                hops: report.hops,
                error_radius: report.error_radius,
                investigated: false,
                unreachable_at: None,
            });
            self.threats.sort_by_key(|m| m.id);
        }
        if self.target.is_none() {
            let promote = match self.primary() {
                None => true,
                Some(p) => {
                    p.id == report.enemy_id || p.investigated || report.observed_tick > p.tick
                }
            };
            if promote {
                self.primary_id = Some(report.enemy_id);
                return true;
            }
        }
        false
    }

    pub(crate) fn contacts_snapshot(&self, current_tick: u32) -> Vec<ContactSnapshot> {
        self.threats
            .iter()
            .filter(|m| current_tick.saturating_sub(m.tick) <= TUNING.memory_expiry_ticks)
            .map(|m| ContactSnapshot {
                enemy_id: m.id,
                position: m.judged,
                source: m.source,
                observed_tick: m.tick,
                age_seconds: current_tick.saturating_sub(m.tick) as f64 * crate::definitions::STEP,
                hops: m.hops,
                error_radius: m.error_radius,
            })
            .collect()
    }

    pub(crate) fn threats_slice(&self) -> &[ThreatMemory] {
        &self.threats
    }

    pub(crate) fn has_better_or_equal(&self, enemy_id: u32, observed_tick: u32, hops: u32) -> bool {
        self.threats.iter().any(|m| {
            m.id == enemy_id
                && (m.tick > observed_tick
                    || (m.tick == observed_tick
                        && (m.source == ContactSource::Seen || m.hops <= hops)))
        })
    }

    #[cfg(test)]
    pub(crate) fn threats(&self) -> &[ThreatMemory] {
        &self.threats
    }

    #[cfg(test)]
    pub(crate) fn remember_for_test(&mut self, position: Point, tick: u32) {
        const SYNTHETIC_ID: u32 = u32::MAX;
        let body = Body::upright(crate::definitions::default_unit_spec());
        if let Some(memory) = self
            .threats
            .iter_mut()
            .find(|memory| memory.id == SYNTHETIC_ID)
        {
            memory.position = position;
            memory.judged = position;
            memory.body = body;
            memory.tick = tick;
            memory.source = ContactSource::Seen;
            memory.hops = 0;
            memory.error_radius = 0.0;
            memory.rearm();
        } else {
            self.threats.push(ThreatMemory {
                id: SYNTHETIC_ID,
                faction: 1,
                position,
                judged: position,
                body,
                tick,
                source: ContactSource::Seen,
                hops: 0,
                error_radius: 0.0,
                investigated: false,
                unreachable_at: None,
            });
        }
        self.primary_id = Some(SYNTHETIC_ID);
    }
}

#[cfg(test)]
#[path = "perception_memory_tests.rs"]
mod tests;
