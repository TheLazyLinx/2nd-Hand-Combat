//! Per-tick morale stage (ADR 0014 §3–§6): consumes combat-accumulated inputs, applies friendly
//! casualty shock (`casualty.rs`, thresholded) and wear (`attrition.rs`), continuous pressure (suppression, flanking, outnumbering), leadership,
//! cohesion, cover, exertion, and recovery, then updates latches with hysteresis.
//!
//! Invariants:
//! - Runs after perception/sharing and before decisions; draws no RNG.
//! - Reads only own perception memory (`Seen`/`Reported`), currently seen hostiles (for the
//!   surrender check), friendly units, and terrain. Never reads an unseen enemy's position.
//! - When no unit has a `MoraleSpec`, `enabled == false` and every entry point returns at once.

use crate::{spatial::SpatialGrid, terrain::Terrain, types::*, unit::Unit, world::WorldView};

mod attrition;
mod casualty;
mod edge;
mod flank;
mod inputs;
mod latch;
mod rally;
mod rescue;
mod shock;
mod surrender;

use casualty::{Casualty, CasualtyKind};
pub(crate) use edge::Edge;

/// Shared across morale updates. Borrow the units only while a check needs them.
struct MoraleTick<'a> {
    spatial: &'a SpatialGrid,
    terrain: Terrain<'a>,
    tick: u32,
    seen: &'a [Vec<crate::perception::Sighting>],
}

impl MoraleTick<'_> {
    fn world<'a>(&'a self, units: &'a [Unit]) -> WorldView<'a> {
        WorldView {
            units,
            spatial: self.spatial,
            terrain: self.terrain,
            tick: self.tick,
        }
    }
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
    /// Leaders whose loss their sections have felt: they broke, gave up or fell. Cleared when one
    /// rallies.
    leader_mourned: Vec<bool>,
    pending_casualties: Vec<Casualty>,
    leaders: Vec<GroupLeader>,
    hits: Vec<(usize, f64)>,
    attrition: attrition::Attrition,
    /// The player's officer, whom morale never breaks (ADR 0021 §9). `None` outside Officer Mode.
    player_officer: Option<u32>,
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
            .map(|m| m.spec.blast_suppression_radius_factor)
            .fold(0.0_f64, f64::max);
        let notice_radius = morale_units()
            .filter_map(casualty::notice_reach)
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
            leader_mourned: vec![false; units.len()],
            pending_casualties: Vec::new(),
            leaders: Vec::new(),
            hits: Vec::new(),
            attrition: attrition::Attrition::new(units),
            player_officer: None,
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

    /// Unit vector from a faction's retreat edge toward the enemy: its front.
    pub(crate) fn front(&self, faction: u32) -> (f64, f64) {
        let (x, y) = self.retreat_edge(faction).direction();
        (-x, -y)
    }

    /// What a side brings from an earlier battle: each squad's `(group, strength, fallen)`.
    pub(crate) fn restore(&mut self, squads: &[(u32, u32, f64)]) {
        for &(group, strength, fallen) in squads {
            self.attrition.restore(group, strength, fallen);
        }
    }

    /// Share of `group` that has fallen, as wear on its morale counts it.
    #[cfg(test)]
    pub(crate) fn share_fallen_for_test(&self, group: u32) -> f64 {
        self.attrition.share_fallen(Some(group))
    }

    /// The battle ends this tick: a broken man who has got within reach of his side's edge by now has
    /// left the map, as the next tick's latch would find him (#313). Nobody else moves; a man killed,
    /// captured or surrendered this tick stays so. True if anyone left.
    pub(crate) fn flee_at_the_end(&self, units: &mut [Unit], map: &ArenaMap) -> bool {
        if !self.enabled {
            return false;
        }
        let mut any = false;
        for u in units.iter_mut().filter(|u| u.can_act() && u.is_broken()) {
            let edge = self.retreat_edge(u.placement.faction);
            let near = edge.distance(map, u.nav.position);
            let Some(m) = u
                .morale
                .as_mut()
                .filter(|m| near <= m.spec.flee_edge_distance)
            else {
                continue;
            };
            m.fled = true;
            m.stance_change = None;
            latch::leave_the_fight(u, false);
            any = true;
        }
        any
    }

    pub(crate) fn retreat_edge(&self, faction: u32) -> Edge {
        self.retreat_edges
            .iter()
            .find(|(f, _)| *f == faction)
            .map_or(Edge::MinY, |&(_, e)| e)
    }

    /// Immediately surrenders Broken units that just entered physical melee contact after movement
    /// (ADR 0015 §7), before melee pairing or combat action selection on that tick.
    pub(crate) fn surrender_indices(&mut self, units: &mut [Unit], indices: &[usize]) {
        if !self.enabled {
            return;
        }
        for &i in indices {
            let u = &mut units[i];
            if !u.can_act() || !u.is_broken() {
                continue;
            }
            let pos = u.nav.position;
            let id = u.placement.id;
            let was_leader = u.placement.group.and_then(|g| self.leader_of(g)) == Some(id);
            if let Some(m) = u.morale.as_mut() {
                m.surrendered = true;
                m.stance_change = None;
            }
            u.combat.behavior = Behavior::Surrendered;
            u.nav.goal = None;
            u.nav.fallback_goal = None;
            u.nav.route.clear();
            u.perception.target = None;
            u.melee = crate::melee::MeleeState::default();
            self.pending_casualties.push(Casualty {
                idx: i,
                position: pos,
                kind: CasualtyKind::Broke,
                was_leader,
            });
        }
    }

    /// Names the man who holds the player's command this tick, before `update`.
    pub(crate) fn set_player_officer(&mut self, id: Option<u32>) {
        self.player_officer = id;
    }

    /// Runs the per-tick morale stage. Returns `true` if any unit fled off the map this tick
    /// (signalling the caller to rebuild `SpatialGrid` immediately).
    #[expect(
        clippy::too_many_arguments,
        reason = "`units` is mutated here, so it cannot travel in a `WorldView`"
    )]
    pub(crate) fn update(
        &mut self,
        units: &mut [Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        scenario: &Scenario,
        tick: u32,
        moved: &[bool],
        seen: &[Vec<crate::perception::Sighting>],
        formations: &crate::formations::FormationSystem,
        rng: &mut u64,
    ) -> bool {
        if !self.enabled {
            return false;
        }
        let mut casualties = std::mem::take(&mut self.pending_casualties);
        for (i, u) in units.iter().enumerate() {
            if !self.dead_announced[i] && (u.is_dead() || u.is_incapacitated()) {
                self.dead_announced[i] = true;
                if !u.is_broken() {
                    self.attrition.record_fallen(u.placement.group);
                }
                let was_leader =
                    u.placement.group.and_then(|g| self.leader_of(g)) == Some(u.placement.id);
                casualties.push(Casualty {
                    idx: i,
                    position: u.nav.position,
                    kind: CasualtyKind::Killed,
                    was_leader,
                });
            }
        }
        for c in &casualties {
            self.notice_casualty(units, spatial, terrain, *c);
        }
        casualties.clear();
        self.pending_casualties = casualties;
        self.resolve_noticed_losses(units, spatial);

        let stage = MoraleTick {
            spatial,
            terrain,
            tick,
            seen,
        };
        let mut any_fled = false;
        for i in 0..units.len() {
            if units[i].morale.is_none() {
                continue;
            }
            if !units[i].can_act() {
                if let Some(m) = units[i].morale.as_mut() {
                    m.pending_suppression = 0.0;
                    m.pending_loss = 0.0;
                    m.pending_casualty = false;
                    m.pending_noticed = 0.0;
                }
                if units[i].is_present() && units[i].is_surrendered() {
                    let helped = rescue::can_be_freed(i, stage.world(units), seen);
                    self.rescue(i, units, helped, tick);
                }
                continue;
            }
            let inputs = self.gather(i, stage.world(units), moved, formations.squad_front(i));
            let shock = self.shock_test(i, units, &inputs, tick, seen.get(i), rng);
            any_fled |= self.apply(i, units, &stage, &inputs, shock);
        }
        self.refresh_leaders(scenario, units);
        any_fled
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

    /// He leads a group.
    pub(crate) fn leads(&self, unit: &Unit) -> bool {
        let id = unit.placement.id;
        self.leaders.iter().any(|g| g.leader == Some(id))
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
}
