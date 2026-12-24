//! Viewer contact deduplication (ADR 0011), split from `fog/mod.rs`: the union of the
//! viewer units' current sightings, unexpired memories, and delayed commander reports, keeping
//! the freshest entry per enemy ID.
//!
//! Invariant: reads only what the viewer's own units see or remember; never an unseen enemy's
//! live position. A remembered enemy stands where the soldier judges him to be (ADR 0030 §3). An
//! enemy the viewer sees lying dead or taken prisoner is no longer a contact, whoever remembers him.

use super::ViewerVisibility;
use crate::{
    definitions::{STEP, TUNING},
    types::*,
    unit::Unit,
};
use std::collections::BTreeMap;

impl ViewerVisibility<'_> {
    /// Computes the deduplicated union of living viewer units' current sightings, unexpired
    /// memories (`Seen` and `Reported`), and optional delayed commander reports, keeping the
    /// freshest entry per enemy ID.
    pub(crate) fn viewer_contacts_with_extra(
        &self,
        units: &[Unit],
        tick: u32,
        extra: &[ViewerContact],
    ) -> Vec<ViewerContact> {
        if self.is_all_seeing {
            return Vec::new();
        }
        let mut by_enemy: BTreeMap<u32, ViewerContact> = BTreeMap::new();
        for (seen_idx, &is_seen) in self.currently_seen_enemy.iter().enumerate() {
            if !is_seen {
                continue;
            }
            let enemy = &units[seen_idx];
            if enemy.is_dead() || enemy.is_incapacitated() {
                continue;
            }
            let candidate = ViewerContact {
                enemy_id: enemy.placement.id,
                faction: enemy.placement.faction,
                position: enemy.nav.position,
                source: ContactSource::Seen,
                currently_seen: true,
                observed_tick: tick,
                age_seconds: 0.0,
                hops: 0,
                error_radius: 0.0,
            };
            merge_contact(&mut by_enemy, candidate);
        }
        for &v_idx in &self.viewer_units {
            let observer = &units[v_idx];
            if !observer.can_act() {
                continue;
            }
            for mem in observer.perception.threats_slice() {
                if tick.saturating_sub(mem.tick) > TUNING.memory_expiry_ticks {
                    continue;
                }
                let candidate = ViewerContact {
                    enemy_id: mem.id,
                    faction: mem.faction,
                    position: mem.judged,
                    source: mem.source,
                    currently_seen: false,
                    observed_tick: mem.tick,
                    age_seconds: tick.saturating_sub(mem.tick) as f64 * STEP,
                    hops: mem.hops,
                    error_radius: mem.error_radius,
                };
                merge_contact(&mut by_enemy, candidate);
            }
        }
        for candidate in extra {
            merge_contact(&mut by_enemy, candidate.clone());
        }
        by_enemy
            .into_values()
            .filter(|c| c.currently_seen || !self.is_id_visible(units, c.enemy_id))
            .collect()
    }
}

fn merge_contact(by_enemy: &mut BTreeMap<u32, ViewerContact>, candidate: ViewerContact) {
    match by_enemy.get_mut(&candidate.enemy_id) {
        Some(existing) => {
            if is_fresher(&candidate, existing) {
                *existing = candidate;
            }
        }
        None => {
            by_enemy.insert(candidate.enemy_id, candidate);
        }
    }
}

fn is_fresher(candidate: &ViewerContact, existing: &ViewerContact) -> bool {
    if candidate.currently_seen != existing.currently_seen {
        return candidate.currently_seen;
    }
    if candidate.observed_tick != existing.observed_tick {
        return candidate.observed_tick > existing.observed_tick;
    }
    if candidate.source != existing.source {
        return candidate.source == ContactSource::Seen;
    }
    candidate.hops < existing.hops
}

#[cfg(test)]
#[path = "contacts_tests.rs"]
mod tests;
