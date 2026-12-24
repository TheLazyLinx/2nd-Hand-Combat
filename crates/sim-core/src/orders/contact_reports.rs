//! Squads' contact reports on their way to the commander, and those he has (ADR 0021 §8).
//!
//! Invariants:
//! - Every contact a squad reports reaches the commander unless he will know at least as much, at
//!   least as soon, from another report. Nothing is dropped because many are on the way.
//! - Delivered reports are kept `COMMANDER_REPORT_RETENTION_SECONDS` (90 s), apart from soldiers'
//!   10 s tactical memory, so 150 m (~50 s) messengers arrive unexpired.

use crate::{
    definitions::{STEP, TUNING},
    types::*,
    unit::ThreatMemory,
};
use std::collections::BTreeMap;

pub(crate) const COMMANDER_REPORT_RETENTION_SECONDS: f64 = 90.0;

/// One enemy as a squad leader knew him when he sent word.
#[derive(Clone, Copy, Debug)]
struct Contact {
    enemy_id: u32,
    faction: u32,
    position: Point,
    observed_tick: u32,
    hops: u32,
    error_radius: f64,
}

impl Contact {
    /// Tells at least as much of the same enemy as `other`: seen later, or as late over no more
    /// relays.
    fn covers(&self, other: &Contact) -> bool {
        self.enemy_id == other.enemy_id
            && (self.observed_tick > other.observed_tick
                || (self.observed_tick == other.observed_tick && self.hops <= other.hops))
    }
}

/// Contact reports on the way, and by enemy ID the best one delivered with its delivery tick.
#[derive(Default)]
pub(super) struct ContactReports {
    pending: Vec<(Contact, u32)>,
    delivered: BTreeMap<u32, (Contact, u32)>,
}

impl ContactReports {
    #[cfg(test)]
    pub(super) fn on_the_way(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Expires what he heard too long ago and hands him the reports due by `tick`.
    pub(super) fn deliver(&mut self, tick: u32) {
        let retention = (COMMANDER_REPORT_RETENTION_SECONDS / STEP).round() as u32;
        self.delivered
            .retain(|_, &mut (_, delivered)| tick.saturating_sub(delivered) <= retention);
        let delivered = &mut self.delivered;
        self.pending.retain(|&(contact, due)| {
            if due > tick {
                return true;
            }
            let known = delivered.get(&contact.enemy_id);
            if known.is_none_or(|(known, _)| !known.covers(&contact)) {
                delivered.insert(contact.enemy_id, (contact, tick));
            }
            false
        });
    }

    /// Sends word of `threats`, one relay further from who saw them, to arrive at `deliver_tick`.
    /// A contact is left out when a report arriving no later covers it.
    pub(super) fn send(&mut self, threats: &[ThreatMemory], deliver_tick: u32) {
        for t in threats {
            let contact = Contact {
                enemy_id: t.id,
                faction: t.faction,
                position: t.judged,
                observed_tick: t.tick,
                hops: t.hops + 1,
                error_radius: t.error_radius + TUNING.contact_report_error_per_hop,
            };
            let covered = self
                .pending
                .iter()
                .any(|(p, due)| *due <= deliver_tick && p.covers(&contact));
            if !covered {
                self.pending.push((contact, deliver_tick));
            }
        }
    }

    /// What he has been told, for `Viewer::Commander` (`currently_seen = false`).
    pub(super) fn viewer_contacts(&self, tick: u32) -> Vec<ViewerContact> {
        self.delivered
            .values()
            .map(|(c, _)| ViewerContact {
                enemy_id: c.enemy_id,
                faction: c.faction,
                position: c.position,
                source: ContactSource::Reported,
                currently_seen: false,
                observed_tick: c.observed_tick,
                age_seconds: tick.saturating_sub(c.observed_tick) as f64 * STEP,
                hops: c.hops,
                error_radius: c.error_radius,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "contact_report_tests.rs"]
mod tests;
