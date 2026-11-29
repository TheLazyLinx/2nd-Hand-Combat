//! Per-tick morale stage (ADR 0014 §3–§6): consumes combat-accumulated inputs, applies friendly
//! casualty shock, continuous pressure (suppression, flanking, outnumbering), leadership,
//! cohesion, cover, exertion, and recovery, then updates latches with hysteresis.
//!
//! Invariants:
//! - Runs after perception/sharing and before decisions; draws no RNG.
//! - Reads only own perception memory (`Seen`/`Reported`), currently seen hostiles (for the
//!   surrender check), friendly units, and terrain. Never reads an unseen enemy's position.
//! - When no unit has a `MoraleSpec`, `enabled == false` and every entry point returns at once.

use crate::{map, spatial::SpatialGrid, terrain::Terrain, types::*, unit::Unit};

mod edge;
mod inputs;
mod latch;
mod shock;

pub(crate) use edge::Edge;

#[derive(Clone, Copy)]
enum CasualtyKind {
    Killed,
    Broke,
}

#[derive(Clone, Copy)]
struct Casualty {
    idx: usize,
    position: Point,
    kind: CasualtyKind,
}

struct GroupLeader {
    group_id: u32,
    parent: Option<u32>,
    leader: Option<u32>,
}

pub(crate) struct MoraleSystem {
    enabled: bool,
    suppression_pad: f64,
    blast_pad: f64,
    notice_radius: f64,
    retreat_edges: Vec<(u32, Edge)>,
    dead_announced: Vec<bool>,
    pending_casualties: Vec<Casualty>,
    leaders: Vec<GroupLeader>,
    hits: Vec<(usize, f64)>,
}

impl MoraleSystem {
    pub(crate) fn new(scenario: &Scenario, units: &[Unit]) -> Self {
        let morale_units = || units.iter().filter(|u| u.morale.is_some());
        let enabled = morale_units().next().is_some();
        let suppression_pad = morale_units()
            .filter_map(|u| u.morale.as_ref().map(|m| m.spec.suppression_radius))
            .fold(0.0_f64, f64::max);
        let blast_pad = morale_units()
            .filter_map(|u| u.morale.as_ref())
            .map(|m| crate::consumables::BLAST_RADIUS * m.spec.blast_suppression_radius_factor)
            .fold(0.0_f64, f64::max);
        let notice_radius = morale_units()
            .map(|u| u.def.voice_range.max(u.def.spotting_range))
            .fold(0.0_f64, f64::max);
        let retreat_edges = scenario
            .factions
            .iter()
            .map(|f| (f.id, edge::retreat_edge(&scenario.map, units, f.id)))
            .collect();
        let mut system = Self {
            enabled,
            suppression_pad,
            blast_pad,
            notice_radius,
            retreat_edges,
            dead_announced: vec![false; units.len()],
            pending_casualties: Vec::new(),
            leaders: Vec::new(),
            hits: Vec::new(),
        };
        if enabled {
            system.refresh_leaders(scenario, units);
        }
        system
    }

    #[inline]
    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Spatial pads for near-miss/impact and blast suppression; both `0.0` disable every combat
    /// hook (legacy path unchanged).
    #[inline]
    pub(crate) fn pads(&self) -> super::events::SuppressionPads {
        super::events::SuppressionPads {
            shot: self.suppression_pad,
            blast: self.blast_pad,
        }
    }

    pub(crate) fn retreat_edge(&self, faction: u32) -> Edge {
        self.retreat_edges
            .iter()
            .find(|(f, _)| *f == faction)
            .map_or(Edge::MinY, |&(_, e)| e)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        units: &mut [Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        scenario: &Scenario,
        tick: u32,
        moved: &[bool],
        seen: &[Vec<usize>],
        rng: &mut u64,
    ) {
        if !self.enabled {
            return;
        }
        let mut casualties = std::mem::take(&mut self.pending_casualties);
        for (i, u) in units.iter().enumerate() {
            if !self.dead_announced[i] && u.vitals.hp <= 0.0 {
                self.dead_announced[i] = true;
                casualties.push(Casualty {
                    idx: i,
                    position: u.nav.position,
                    kind: CasualtyKind::Killed,
                });
            }
        }
        for c in &casualties {
            self.apply_casualty(units, spatial, terrain, *c);
        }
        casualties.clear();
        self.pending_casualties = casualties;

        for i in 0..units.len() {
            if units[i].morale.is_none() {
                continue;
            }
            if !units[i].can_act() {
                if let Some(m) = units[i].morale.as_mut() {
                    m.pending_suppression = 0.0;
                    m.pending_loss = 0.0;
                }
                continue;
            }
            let inputs = self.gather(i, units, spatial, terrain, tick, moved, seen);
            let shock = self.shock_test(i, units, &inputs, tick, seen.get(i), rng);
            self.apply(i, units, terrain, tick, &inputs, shock);
        }
        self.refresh_leaders(scenario, units);
    }

    fn refresh_leaders(&mut self, scenario: &Scenario, units: &[Unit]) {
        self.leaders.clear();
        for g in &scenario.groups {
            self.leaders.push(GroupLeader {
                group_id: g.id,
                parent: g.parent,
                leader: crate::groups::acting_leader(&scenario.groups, units, g.id),
            });
        }
    }

    fn leader_of(&self, group: u32) -> Option<u32> {
        self.leaders
            .iter()
            .find(|g| g.group_id == group)
            .and_then(|g| g.leader)
    }

    fn parent_of(&self, group: u32) -> Option<u32> {
        self.leaders
            .iter()
            .find(|g| g.group_id == group)
            .and_then(|g| g.parent)
    }

    fn apply_casualty(
        &mut self,
        units: &mut [Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        c: Casualty,
    ) {
        let victim = &units[c.idx];
        let faction = victim.placement.faction;
        let group = victim.placement.group;
        let was_leader = group.and_then(|g| self.leader_of(g)) == Some(victim.placement.id);
        let target_height = victim.def.target_heights[1];
        self.hits.clear();
        let hits = &mut self.hits;
        spatial.query_ally_radius(c.position, self.notice_radius, faction, |entry| {
            let j = entry.index();
            if j == c.idx || entry.faction != faction {
                return;
            }
            let observer = &units[j];
            let Some(m) = observer.morale.as_ref() else {
                return;
            };
            if !observer.can_act() {
                return;
            }
            let d = entry.position.distance(c.position);
            let heard = d <= observer.def.voice_range;
            let saw = !heard
                && d <= observer.def.spotting_range
                && map::visible_t(
                    terrain,
                    entry.position,
                    c.position,
                    observer.def.eye_height,
                    target_height,
                );
            if heard || saw {
                let shock = match c.kind {
                    CasualtyKind::Killed => m.spec.casualty_shock,
                    CasualtyKind::Broke => m.spec.break_shock,
                };
                hits.push((j, if was_leader { 2.0 * shock } else { shock }));
            }
        });
        for &(j, shock) in &self.hits {
            if let Some(m) = units[j].morale.as_mut() {
                m.pending_loss += shock;
                m.pending_casualty = true;
            }
        }
        if was_leader {
            for (j, u) in units.iter_mut().enumerate() {
                if j == c.idx || u.placement.group != group || !u.can_act() {
                    continue;
                }
                if let Some(m) = u.morale.as_mut() {
                    m.pending_loss += m.spec.leader_loss_shock;
                }
            }
        }
    }
}
