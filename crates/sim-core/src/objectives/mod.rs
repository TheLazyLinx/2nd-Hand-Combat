//! Territorial objective zones, capture/contest progress, and fog-of-war filtering (ADR 0020).
//!
//! Invariants:
//! - Scenarios with `objective_zones.is_empty()` skip all work and allocate nothing.
//! - Only combat-effective units (`Unit::is_combat_effective()`) capture, hold, or contest a zone;
//!   dead, `Broken`, `Surrendered`, and `Fled` soldiers never influence objectives.
//! - Objective evaluation consumes zero RNG and never mutates unit state.
//! - Capture takes at least `MIN_CONSOLIDATION_SECONDS` of uncontested control, whatever shorter
//!   `holdSeconds` a scenario authors (ADR 0031 §4); longer authored holds are kept.
//! - Non-omniscient viewers (`Faction` / `Group`) never learn live enemy capture/contest state in
//!   an unobserved zone; viewer queries are strictly read-only (`&self`).

mod validation;

#[cfg(test)]
mod tests;

pub use validation::ENGINE_MAX_OBJECTIVE_ZONES;
pub(crate) use validation::{shape_fits, structural_objective_problem, validate_objectives};

use crate::{
    definitions::STEP,
    fog::ViewerVisibility,
    map,
    perception::Sighting,
    terrain::Terrain,
    types::*,
    unit::{Body, Unit},
};
use std::collections::BTreeSet;

pub(crate) const OBJECTIVE_DECAY_FACTOR: f64 = 0.5;
/// Engine floor on a zone's capture time: a sprint through does not take it (ADR 0031 §4).
pub(crate) const MIN_CONSOLIDATION_SECONDS: f64 = 45.0;
const PROGRESS_EPS: f64 = 1e-9;

/// A sighting is ordered by the capture it confirms. This internal timestamp is never
/// published. Two sightings of the same tenure agree, even if their runners cross.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ObjectiveSight {
    pub owner: Option<u32>,
    /// Zero is the briefing, never a squad report.
    pub capture_tick: u32,
}

#[derive(Clone, Debug)]
struct ObjectiveZoneRuntime {
    id: u32,
    shape: ObjectiveZoneShape,
    hold_seconds: f64,
    initial_owner: Option<u32>,
    owner: Option<u32>,
    capture_tick: u32,
    capturing_faction: Option<u32>,
    progress: f64,
    contested: bool,
    /// Last owner observed by each faction `(faction_id, known_owner)` for fog-of-war privacy.
    known_owner_by_faction: Vec<(u32, Option<u32>)>,
    /// Last owner observed by each group subtree `(group_id, known_owner)`.
    known_owner_by_group: Vec<(u32, ObjectiveSight)>,
}

pub(crate) struct ObjectiveSystem {
    zones: Vec<ObjectiveZoneRuntime>,
    group_subtrees: Vec<(u32, BTreeSet<u32>)>,
    present_scratch: Vec<u32>,
}

impl ObjectiveSystem {
    pub(crate) fn new(scenario: &Scenario) -> Self {
        if scenario.objective_zones.is_empty() {
            return Self {
                zones: Vec::new(),
                group_subtrees: Vec::new(),
                present_scratch: Vec::new(),
            };
        }
        let group_subtrees: Vec<(u32, BTreeSet<u32>)> = scenario
            .groups
            .iter()
            .map(|g| {
                (
                    g.id,
                    crate::groups::group_subtree_ids(&scenario.groups, g.id),
                )
            })
            .collect();
        let zones = scenario
            .objective_zones
            .iter()
            .map(|def| ObjectiveZoneRuntime {
                id: def.id,
                shape: def.shape,
                hold_seconds: def.hold_seconds.max(MIN_CONSOLIDATION_SECONDS),
                initial_owner: def.initial_owner,
                owner: def.initial_owner,
                capturing_faction: None,
                progress: 0.0,
                contested: false,
                capture_tick: 0,
                known_owner_by_faction: scenario
                    .factions
                    .iter()
                    .map(|f| (f.id, def.initial_owner))
                    .collect(),
                known_owner_by_group: scenario
                    .groups
                    .iter()
                    .map(|g| {
                        (
                            g.id,
                            ObjectiveSight {
                                owner: def.initial_owner,
                                capture_tick: 0,
                            },
                        )
                    })
                    .collect(),
            })
            .collect();
        Self {
            zones,
            group_subtrees,
            present_scratch: Vec::new(),
        }
    }

    /// Advances capture/contest state for all objective zones and updates observed owners.
    pub(crate) fn step(
        &mut self,
        units: &[Unit],
        terrain: Terrain<'_>,
        post_observations: &[Vec<Sighting>],
        tick: u32,
    ) {
        if self.zones.is_empty() {
            return;
        }
        for z in &mut self.zones {
            self.present_scratch.clear();
            for u in units {
                if u.is_combat_effective()
                    && z.shape.contains(u.nav.position)
                    && !self.present_scratch.contains(&u.placement.faction)
                {
                    self.present_scratch.push(u.placement.faction);
                }
            }
            let rate = STEP / z.hold_seconds;
            if self.present_scratch.is_empty() {
                z.contested = false;
                if z.progress > 0.0 {
                    z.progress = (z.progress - OBJECTIVE_DECAY_FACTOR * rate).max(0.0);
                    if z.progress <= PROGRESS_EPS {
                        z.progress = 0.0;
                        z.capturing_faction = None;
                    }
                }
            } else if any_hostile_pair(&self.present_scratch) {
                z.contested = true;
            } else {
                z.contested = false;
                let f = self.present_scratch[0];
                if z.owner == Some(f) {
                    if z.progress > 0.0 {
                        z.progress = (z.progress - rate).max(0.0);
                        if z.progress <= PROGRESS_EPS {
                            z.progress = 0.0;
                            z.capturing_faction = None;
                        }
                    }
                } else if z.capturing_faction.is_some_and(|other| other != f) && z.progress > 0.0 {
                    z.progress = (z.progress - rate).max(0.0);
                    if z.progress <= PROGRESS_EPS {
                        z.progress = 0.0;
                        z.capturing_faction = Some(f);
                    }
                } else {
                    z.capturing_faction = Some(f);
                    z.progress = (z.progress + rate).min(1.0);
                    if z.progress >= 1.0 - PROGRESS_EPS {
                        z.owner = Some(f);
                        z.capture_tick = tick;
                        z.progress = 0.0;
                        z.capturing_faction = None;
                    }
                }
            }

            // Update fog-of-war last-known owners only when actual ownership differs (zero raycasts
            // while ownership matches last observation).
            for (fid, known) in &mut z.known_owner_by_faction {
                if *known == z.owner {
                    continue;
                }
                let observed = z.owner == Some(*fid)
                    || units.iter().enumerate().any(|(idx, u)| {
                        u.placement.faction == *fid
                            && unit_observes_zone_or_occupant(
                                u,
                                z.shape,
                                terrain,
                                units,
                                post_observations.get(idx),
                            )
                    });
                if observed {
                    *known = z.owner;
                }
            }
            for ((_gid, known), (_, subtree)) in z
                .known_owner_by_group
                .iter_mut()
                .zip(self.group_subtrees.iter())
            {
                if known.capture_tick == z.capture_tick {
                    continue;
                }
                let observed = units.iter().enumerate().any(|(idx, u)| {
                    u.placement.group.is_some_and(|gid| subtree.contains(&gid))
                        && unit_observes_zone_or_occupant(
                            u,
                            z.shape,
                            terrain,
                            units,
                            post_observations.get(idx),
                        )
                });
                if observed {
                    *known = ObjectiveSight {
                        owner: z.owner,
                        capture_tick: z.capture_tick,
                    };
                }
            }
        }
    }

    /// Immediate territorial victory (ADR 0020 §3): one faction owns every zone and did not
    /// already own every zone at tick 0.
    pub(crate) fn immediate_winner(&self) -> Option<u32> {
        let first_owner = self.zones.first()?.owner?;
        let owns_all = self.zones.iter().all(|z| z.owner == Some(first_owner));
        let owned_all_at_start = self
            .zones
            .iter()
            .all(|z| z.initial_owner == Some(first_owner));
        (owns_all && !owned_all_at_start).then_some(first_owner)
    }

    /// Who owns each zone, by zone ID, whatever anybody knows of it.
    pub(crate) fn owners(&self) -> Vec<(u32, Option<u32>)> {
        self.zones.iter().map(|z| (z.id, z.owner)).collect()
    }

    /// Whether any zone is contested or part-captured.
    pub(crate) fn any_in_dispute(&self) -> bool {
        self.zones.iter().any(|z| z.contested || z.progress > 0.0)
    }

    /// Whether any zone is part-captured with nobody disputing it.
    pub(crate) fn any_being_captured(&self) -> bool {
        self.zones.iter().any(|z| !z.contested && z.progress > 0.0)
    }

    /// Time-limit territorial victory (ADR 0020 §3): one faction strictly owns more zones than
    /// every hostile faction (and at least one zone). Only the factions in `able`, those with men
    /// still fit to fight, count: a destroyed side keeps its zones on the map but wins nothing.
    pub(crate) fn timeout_winner(&self, scenario: &Scenario, able: &[u32]) -> Option<u32> {
        if self.zones.is_empty() {
            return None;
        }
        let owned_count = |fid: u32| self.zones.iter().filter(|z| z.owner == Some(fid)).count();
        let fighting = || scenario.factions.iter().filter(|f| able.contains(&f.id));
        for f in fighting() {
            let mine = owned_count(f.id);
            if mine == 0 {
                continue;
            }
            let strictly_ahead = fighting()
                .filter(|o| is_hostile(f.id, o.id))
                .all(|o| mine > owned_count(o.id));
            if strictly_ahead {
                return Some(f.id);
            }
        }
        None
    }

    /// Whether any zone changed hands on tick `tick`.
    pub(crate) fn captured_at(&self, tick: u32) -> bool {
        tick > 0 && self.zones.iter().any(|z| z.capture_tick == tick)
    }

    /// Whether a side hostile to `faction` with men still fit to fight (`able`) owns more zones.
    pub(crate) fn enemy_ahead(&self, faction: u32, able: &[u32]) -> bool {
        let owned = |f: u32| self.zones.iter().filter(|z| z.owner == Some(f)).count();
        let enemies = self.zones.iter().filter_map(|z| z.owner);
        enemies
            .filter(|&f| is_hostile(faction, f) && able.contains(&f))
            .any(|f| owned(f) > owned(faction))
    }

    /// Whether every zone `winner` owns was its own from the start and never changed hands, so a
    /// time-limit win is reported as held rather than captured.
    pub(crate) fn held_from_start(&self, winner: u32) -> bool {
        self.zones
            .iter()
            .filter(|z| z.owner == Some(winner))
            .all(|z| z.initial_owner == Some(winner) && z.capture_tick == 0)
    }

    /// Last-observed objective owners for `group_id` (used by Officer Mode squad report pipeline).
    pub(crate) fn group_known_owners(&self, group_id: u32) -> Vec<(u32, Option<u32>)> {
        self.group_sights(group_id)
            .map(|(id, sight)| (id, sight.owner))
            .collect()
    }

    pub(crate) fn group_sights(
        &self,
        group_id: u32,
    ) -> impl Iterator<Item = (u32, ObjectiveSight)> + '_ {
        self.zones.iter().filter_map(move |z| {
            z.known_owner_by_group
                .iter()
                .find(|(gid, _)| *gid == group_id)
                .map(|&(_, owner)| (z.id, owner))
        })
    }

    /// Updates `CommanderIntel` directly when the active commander personally observes an
    /// objective zone or an occupant inside it.
    pub(crate) fn record_commander_sight(
        &self,
        commander: &Unit,
        terrain: Terrain<'_>,
        units: &[Unit],
        sightings: Option<&Vec<Sighting>>,
        intel: &mut crate::orders::CommanderIntel,
    ) {
        if self.zones.is_empty() || !commander.can_act() {
            return;
        }
        for z in &self.zones {
            if intel.confirmed_capture_tick(z.id) >= z.capture_tick {
                continue;
            }
            if unit_observes_zone_or_occupant(commander, z.shape, terrain, units, sightings) {
                intel.confirm_objective(
                    z.id,
                    ObjectiveSight {
                        owner: z.owner,
                        capture_tick: z.capture_tick,
                    },
                );
            }
        }
    }

    /// Viewer-filtered presentation snapshots (ADR 0020 §5); strictly read-only (`&self`).
    pub(crate) fn snapshots_for_viewer(
        &self,
        viewer: &Viewer,
        vis: &ViewerVisibility,
        units: &[Unit],
        terrain: Terrain<'_>,
        commander_intel: Option<&crate::orders::CommanderIntel>,
    ) -> Vec<ObjectiveZoneSnapshot> {
        if self.zones.is_empty() {
            return Vec::new();
        }
        self.zones
            .iter()
            .map(|z| {
                if matches!(viewer, Viewer::AllSeeing) {
                    return ObjectiveZoneSnapshot {
                        id: z.id,
                        owner: z.owner,
                        capturing_faction: z.capturing_faction,
                        progress: z.progress,
                        contested: z.contested,
                    };
                }
                let observed_now = vis
                    .viewer_unit_indices()
                    .iter()
                    .any(|&idx| unit_observes_zone(&units[idx], z.shape, terrain))
                    || units.iter().enumerate().any(|(idx, u)| {
                        vis.is_currently_seen_enemy(idx) && z.shape.contains(u.nav.position)
                    });
                if observed_now {
                    ObjectiveZoneSnapshot {
                        id: z.id,
                        owner: z.owner,
                        capturing_faction: z.capturing_faction,
                        progress: z.progress,
                        contested: z.contested,
                    }
                } else {
                    let known_owner = match viewer {
                        Viewer::AllSeeing => z.owner,
                        Viewer::Faction { faction_id } => z
                            .known_owner_by_faction
                            .iter()
                            .find(|(fid, _)| fid == faction_id)
                            .map_or(z.initial_owner, |&(_, owner)| owner),
                        Viewer::Group { group_id } => z
                            .known_owner_by_group
                            .iter()
                            .find(|(gid, _)| gid == group_id)
                            .map_or(z.initial_owner, |&(_, sight)| sight.owner),
                        Viewer::Commander { .. } => commander_intel
                            .and_then(|ci| ci.known_objective_owner(z.id))
                            .unwrap_or(z.initial_owner),
                    };
                    ObjectiveZoneSnapshot {
                        id: z.id,
                        owner: known_owner,
                        capturing_faction: None,
                        progress: 0.0,
                        contested: false,
                    }
                }
            })
            .collect()
    }
}

fn unit_observes_zone(observer: &Unit, shape: ObjectiveZoneShape, terrain: Terrain<'_>) -> bool {
    if !observer.can_act() {
        return false;
    }
    if shape.contains(observer.nav.position) {
        return true;
    }
    let center = shape.center();
    let dist = observer.nav.position.distance(center);
    if dist > observer.spotting_range() + 1e-6 {
        return false;
    }
    map::visible_t(
        terrain,
        observer.nav.position,
        center,
        observer.body().eye_height(),
        1.0,
    ) && map::spotting_cost_t(
        terrain,
        observer.nav.position,
        center,
        observer.body(),
        Body::upright(observer.standing_def),
    ) <= observer.spotting_range() + 1e-6
}

fn unit_observes_zone_or_occupant(
    observer: &Unit,
    shape: ObjectiveZoneShape,
    terrain: Terrain<'_>,
    units: &[Unit],
    sightings: Option<&Vec<Sighting>>,
) -> bool {
    if !observer.can_act() {
        return false;
    }
    if unit_observes_zone(observer, shape, terrain) {
        return true;
    }
    sightings.is_some_and(|list| {
        list.iter().any(|s| {
            units
                .get(s.index)
                .is_some_and(|t| t.can_act() && shape.contains(t.nav.position))
        })
    })
}
