//! Contact sharing along the recursive group tree (ADR 0010, ADR 0011).
//!
//! Invariant:
//! - Reports copy only stored `ThreatMemory` observations (`enemy_id`, stored position, observed
//!   `UnitSpec`, original `observed_tick`, `hops`, `error_radius`) — never an unseen enemy's live state.
//! - Ungrouped scenarios (`groups.is_empty()`) perform zero work and consume zero RNG.
//! - Report generation runs on a staggered per-group cadence over precomputed member index lists
//!   in deterministic group-ID and unit-ID order.

use crate::{
    definitions::{STEP, TUNING},
    dispersion, map,
    terrain::Terrain,
    types::*,
    unit::{ContactReport, Unit},
};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Hard per-receiver cap on queued in-flight reports to keep memory and lookup strictly bounded.
const MAX_PENDING_PER_UNIT: usize = 64;

#[derive(Clone, Debug)]
struct GroupRuntime {
    group_id: u32,
    parent_group_idx: Option<usize>,
    designated_leader_idx: Option<usize>,
    /// Indices into `Battle::units`, sorted in ascending unit-ID order.
    members: Vec<usize>,
}

impl GroupRuntime {
    #[inline]
    fn acting_leader_idx(&self, units: &[Unit]) -> Option<usize> {
        if let Some(idx) = self.designated_leader_idx {
            if units[idx].can_act() {
                return Some(idx);
            }
        }
        self.members
            .iter()
            .copied()
            .find(|&idx| units[idx].can_act())
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingReport {
    report: ContactReport,
    deliver_tick: u32,
}

pub(crate) struct SharingState {
    groups: Vec<GroupRuntime>,
    pending_by_receiver: Vec<Vec<PendingReport>>,
    pending_total: usize,
    due_scratch: Vec<PendingReport>,
    enabled: bool,
}

impl SharingState {
    /// Builds precomputed per-group member and leader indices once at `Battle::new`.
    /// `units` must already be sorted by `placement.id`.
    pub(crate) fn new(scenario_groups: &[GroupDefinition], units: &[Unit]) -> Self {
        if scenario_groups.is_empty() {
            return Self {
                groups: Vec::new(),
                pending_by_receiver: Vec::new(),
                pending_total: 0,
                due_scratch: Vec::new(),
                enabled: true,
            };
        }
        let mut sorted_defs: Vec<&GroupDefinition> = scenario_groups.iter().collect();
        sorted_defs.sort_by_key(|g| g.id);

        let group_idx_by_id: HashMap<u32, usize> = sorted_defs
            .iter()
            .enumerate()
            .map(|(idx, g)| (g.id, idx))
            .collect();
        let unit_idx_by_id: HashMap<u32, usize> = units
            .iter()
            .enumerate()
            .map(|(idx, u)| (u.placement.id, idx))
            .collect();

        let mut groups: Vec<GroupRuntime> = sorted_defs
            .iter()
            .map(|g| GroupRuntime {
                group_id: g.id,
                parent_group_idx: g.parent.and_then(|pid| group_idx_by_id.get(&pid).copied()),
                designated_leader_idx: g.leader.and_then(|uid| unit_idx_by_id.get(&uid).copied()),
                members: Vec::new(),
            })
            .collect();

        for (unit_idx, unit) in units.iter().enumerate() {
            if let Some(gid) = unit.placement.group {
                if let Some(&gidx) = group_idx_by_id.get(&gid) {
                    groups[gidx].members.push(unit_idx);
                }
            }
        }

        Self {
            groups,
            pending_by_receiver: vec![Vec::new(); units.len()],
            pending_total: 0,
            due_scratch: Vec::new(),
            enabled: true,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Delivers matured reports and schedules new reports for groups due on `tick`.
    /// Runs in the perception phase before decisions so receivers react on the arrival tick.
    pub(crate) fn step(
        &mut self,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        tick: u32,
        rng: &mut u64,
    ) {
        if !self.enabled || self.groups.is_empty() {
            return;
        }
        self.deliver_due(units, tick);
        self.dispatch_due_groups(units, terrain, tick, rng);
    }

    fn deliver_due(&mut self, units: &mut [Unit], tick: u32) {
        if self.pending_total == 0 {
            return;
        }
        for (receiver_idx, queue) in self.pending_by_receiver.iter_mut().enumerate() {
            if queue.is_empty() {
                continue;
            }
            self.due_scratch.clear();
            let mut keep = 0usize;
            for i in 0..queue.len() {
                let item = queue[i];
                if item.deliver_tick <= tick {
                    self.due_scratch.push(item);
                } else {
                    queue[keep] = item;
                    keep += 1;
                }
            }
            let delivered = queue.len() - keep;
            if delivered == 0 {
                continue;
            }
            queue.truncate(keep);
            self.pending_total -= delivered;

            if !units[receiver_idx].can_act() {
                continue;
            }
            self.due_scratch
                .sort_by_key(|r| (r.report.enemy_id, r.report.observed_tick, r.report.hops));
            for report in self.due_scratch.drain(..) {
                if units[receiver_idx]
                    .perception
                    .receive_report(tick, &report.report)
                {
                    units[receiver_idx].needs_decision = true;
                }
            }
        }
    }

    fn dispatch_due_groups(
        &mut self,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
        rng: &mut u64,
    ) {
        let interval = TUNING.sharing_interval_ticks;
        let group_count = self.groups.len();
        for gidx in 0..group_count {
            let group_id = self.groups[gidx].group_id;
            if !(u64::from(tick) + u64::from(group_id)).is_multiple_of(u64::from(interval)) {
                continue;
            }

            // Channel 1: direct living members of the same group within voice range.
            let member_count = self.groups[gidx].members.len();
            for s_pos in 0..member_count {
                let sender_idx = self.groups[gidx].members[s_pos];
                if !units[sender_idx].can_act()
                    || units[sender_idx].perception.threats_slice().is_empty()
                {
                    continue;
                }
                for r_pos in 0..member_count {
                    if s_pos == r_pos {
                        continue;
                    }
                    let receiver_idx = self.groups[gidx].members[r_pos];
                    if !units[receiver_idx].can_act()
                        || !in_voice_range(&units[sender_idx], &units[receiver_idx])
                    {
                        continue;
                    }
                    self.queue_pair(units, terrain, tick, rng, sender_idx, receiver_idx);
                }
            }

            // Channel 2: bidirectional link between this group's acting leader and its parent's acting leader.
            if let Some(parent_idx) = self.groups[gidx].parent_group_idx {
                if let (Some(child_leader), Some(parent_leader)) = (
                    self.groups[gidx].acting_leader_idx(units),
                    self.groups[parent_idx].acting_leader_idx(units),
                ) {
                    if child_leader != parent_leader
                        && in_voice_range(&units[child_leader], &units[parent_leader])
                    {
                        self.queue_pair(units, terrain, tick, rng, child_leader, parent_leader);
                        self.queue_pair(units, terrain, tick, rng, parent_leader, child_leader);
                    }
                }
            }
        }
    }

    fn queue_pair(
        &mut self,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
        rng: &mut u64,
        sender_idx: usize,
        receiver_idx: usize,
    ) {
        let sender = &units[sender_idx];
        let receiver = &units[receiver_idx];
        let delay_ticks = (sender.def.report_delay_seconds / STEP).round().max(1.0) as u32;
        let deliver_tick = tick.saturating_add(delay_ticks);
        let err_per_hop = TUNING.contact_report_error_per_hop;
        let queue = &mut self.pending_by_receiver[receiver_idx];

        for contact in sender.perception.threats_slice() {
            if contact.hops >= TUNING.max_contact_hops {
                continue;
            }
            if deliver_tick.saturating_sub(contact.tick) > TUNING.memory_expiry_ticks {
                continue;
            }
            let next_hops = contact.hops + 1;
            if receiver
                .perception
                .has_better_or_equal(contact.id, contact.tick, next_hops)
            {
                continue;
            }

            // Skip if an equal-or-better report for this enemy is already queued in flight.
            if queue.iter().any(|p| {
                let p = &p.report;
                p.enemy_id == contact.id
                    && (p.observed_tick > contact.tick
                        || (p.observed_tick == contact.tick && p.hops <= next_hops))
            }) {
                continue;
            }
            // Only overwrite in-place when a report for the exact same enemy & deliver_tick exists;
            // never push forward the deliver_tick of an earlier in-flight report (prevents starvation
            // when an observer maintains continuous line of sight).
            let same_delivery_slot = queue
                .iter()
                .position(|p| p.report.enemy_id == contact.id && p.deliver_tick == deliver_tick);
            if same_delivery_slot.is_none() && queue.len() >= MAX_PENDING_PER_UNIT {
                continue;
            }

            let angle = 2.0 * PI * dispersion::next_uniform(rng);
            let radius = err_per_hop * dispersion::next_uniform(rng).sqrt();
            let (sin_a, cos_a) = angle.sin_cos();
            let position =
                clamp_traversable(terrain, contact.position, radius * cos_a, radius * sin_a);
            let report = PendingReport {
                report: ContactReport {
                    enemy_id: contact.id,
                    enemy_faction: contact.faction,
                    position,
                    def: contact.def,
                    observed_tick: contact.tick,
                    hops: next_hops,
                    error_radius: contact.error_radius + err_per_hop,
                },
                deliver_tick,
            };

            if let Some(idx) = same_delivery_slot {
                queue[idx] = report;
            } else {
                queue.push(report);
                self.pending_total += 1;
            }
        }
    }
}

#[inline]
fn in_voice_range(a: &Unit, b: &Unit) -> bool {
    let range = crate::morale::noise::effective_voice_range(a, b);
    a.nav.position.distance(b.nav.position) <= range + 1e-9
}

/// Applies `(dx, dy)` onto `origin`, clamping inside the map and backing off along the same vector
/// if the perturbed point falls inside a solid obstacle. Never increases distance from `origin`.
fn clamp_traversable(terrain: Terrain<'_>, origin: Point, dx: f64, dy: f64) -> Point {
    let max_x = (terrain.map.width as f64 - 0.05).max(0.05);
    let max_y = (terrain.map.height as f64 - 0.05).max(0.05);
    for scale in [1.0, 0.5] {
        let candidate = Point {
            x: (origin.x + dx * scale).clamp(0.05, max_x),
            y: (origin.y + dy * scale).clamp(0.05, max_y),
        };
        if !map::blocked_t(terrain, candidate) {
            return candidate;
        }
    }
    origin
}

#[cfg(test)]
mod tests {
    use crate::{
        definitions::{catalog, default_factions, default_unit_spec, TUNING},
        types::*,
        unit::{ContactReport, PerceptionMemory},
        Battle,
    };

    #[test]
    fn own_sighting_supersedes_same_or_older_report_and_respects_expiry() {
        let mut mem = PerceptionMemory::default();
        let def = default_unit_spec();
        let seen_pos = Point { x: 10.0, y: 5.0 };
        let reported_pos = Point { x: 11.0, y: 5.0 };
        let report = |enemy_id, position, observed_tick, hops, error_radius| ContactReport {
            enemy_id,
            enemy_faction: 1,
            position,
            def,
            observed_tick,
            hops,
            error_radius,
        };

        // Direct sighting at tick 50.
        mem.update_observations(50, &[(9, 1, seen_pos, def, 50)]);
        assert_eq!(mem.threats().len(), 1);
        assert_eq!(mem.threats()[0].source, ContactSource::Seen);
        assert_eq!(mem.threats()[0].hops, 0);

        // Lose direct sight at tick 51; memory remains Seen(tick=50).
        mem.update_observations(51, &[]);
        // Report with same observed_tick (50) or older (40) must NOT supersede own Seen sighting.
        assert!(!mem.receive_report(60, &report(9, reported_pos, 50, 1, 1.5)));
        assert!(!mem.receive_report(60, &report(9, reported_pos, 40, 1, 1.5)));
        assert_eq!(mem.threats()[0].source, ContactSource::Seen);
        assert_eq!(mem.threats()[0].position, seen_pos);

        // Strictly fresher report (observed_tick = 55 > 50) updates stale memory to Reported.
        assert!(mem.receive_report(60, &report(9, reported_pos, 55, 2, 3.0)));
        assert_eq!(mem.threats()[0].source, ContactSource::Reported);
        assert_eq!(mem.threats()[0].hops, 2);
        assert_eq!(mem.threats()[0].position, reported_pos);

        // Same observed_tick with fewer hops (1 < 2) improves the report.
        assert!(mem.receive_report(61, &report(9, seen_pos, 55, 1, 1.5)));
        assert_eq!(mem.threats()[0].hops, 1);

        // Already-expired report is ignored.
        let expired_tick = 61 + TUNING.memory_expiry_ticks + 1;
        assert!(!mem.receive_report(expired_tick, &report(10, reported_pos, 55, 1, 1.5)));
        assert!(mem.threats().iter().all(|m| m.id != 10));

        // Own sighting at tick 62 immediately supersedes Reported back to Seen(hops=0).
        mem.update_observations(62, &[(9, 1, seen_pos, def, 62)]);
        assert_eq!(mem.threats()[0].source, ContactSource::Seen);
        assert_eq!(mem.threats()[0].hops, 0);
        assert_eq!(mem.threats()[0].error_radius, 0.0);
    }

    #[test]
    fn ungrouped_battle_is_identical_with_sharing_on_and_off() {
        let cat = catalog();
        let scenario = Scenario {
            map: cat.maps[0].map.clone(),
            seed: 17,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 4.5, y: 6.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 4.5, y: 12.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 3,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 27.5, y: 6.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 4,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 27.5, y: 12.5 },
                    doctrine: DoctrineOverrides::default(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(180.0),
        };

        let mut on = Battle::new(scenario.clone()).unwrap();
        let mut off = Battle::new(scenario).unwrap();
        off.set_sharing_enabled(false);

        for _ in 0..300 {
            on.step();
            off.step();
            assert_eq!(on.snapshot(), off.snapshot());
            if on.is_finished() {
                break;
            }
        }
    }

    #[test]
    fn high_group_id_dispatch_does_not_overflow_or_wrap_cadence() {
        let mut map = ArenaMap::flat(32, 16);
        map.obstacles.push(Obstacle {
            x: 10,
            y: 0,
            width: 1,
            height: 16,
            height_metres: 3.0,
        });
        let high_group = u32::MAX;
        let mut u1 = UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: Point { x: 5.5, y: 5.5 },
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..DoctrineOverrides::default()
            },
            group: Some(high_group),
            loadout: Some(UnitLoadout::Inline { entries: vec![] }),
            ..Default::default()
        };
        let mut u2 = u1.clone();
        u2.id = 2;
        u2.position = Point { x: 14.5, y: 5.5 };
        let mut enemy = u1.clone();
        enemy.id = 10;
        enemy.faction = 1;
        enemy.group = None;
        enemy.position = Point { x: 22.5, y: 5.5 };
        u1.position = Point { x: 5.5, y: 5.5 };

        let scenario = Scenario {
            map,
            seed: 9,
            factions: default_factions(),
            groups: vec![GroupDefinition {
                id: high_group,
                name: "High ID Group".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            loadouts: vec![],
            units: vec![u1, u2, enemy],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(60.0),
        };
        let mut battle = Battle::new(scenario).unwrap();
        // Advance past several sharing intervals + report delivery delay; must not overflow u32.
        for _ in 0..80 {
            battle.step();
        }
        let snap = battle.snapshot();
        let listener = snap.units.iter().find(|u| u.id == 1).unwrap();
        assert!(
            listener
                .contacts
                .iter()
                .any(|c| c.enemy_id == 10 && c.source == ContactSource::Reported),
            "expected report relayed cleanly for group_id = u32::MAX"
        );
    }
}
