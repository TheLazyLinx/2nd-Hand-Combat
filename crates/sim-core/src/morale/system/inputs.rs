//! Per-unit morale inputs gathered each tick (ADR 0014 §4): leadership, cohesion, cover,
//! flanking/outnumbering from known (`Seen`/`Reported`) threats only, quiet time, sustenance,
//! movement, and the cornered-surrender check against currently seen hostiles.

use super::{flank::Spread, MoraleSystem};
use crate::{
    definitions::{STEP, TUNING},
    sustainment,
    types::*,
    unit::{ThreatMemory, Unit},
    world::WorldView,
};

#[derive(Default)]
pub(super) struct Inputs {
    /// His leader is by him; for a Broken man, any unbroken leader of his side (`rally.rs`).
    pub leader_present: bool,
    pub allies: usize,
    pub in_cover: bool,
    pub flanked: bool,
    /// He is in a building, where being flanked matters less.
    pub indoors: bool,
    pub outnumber_ratio: f64,
    pub quiet: bool,
    pub shortage: bool,
    pub moved: bool,
    /// Cornered if Broken (seen hostile across the escape, no route, or melee contact).
    pub cornered: bool,
}

impl MoraleSystem {
    fn leadership(&self, i: usize, units: &[Unit]) -> bool {
        let u = &units[i];
        let Some(group) = u.placement.group else {
            return false;
        };
        let mut leader = self.leader_of(group);
        if leader == Some(u.placement.id) {
            leader = self.parent_of(group).and_then(|p| self.leader_of(p));
        }
        let Some(leader_id) = leader else {
            return false;
        };
        let Ok(idx) = units.binary_search_by_key(&leader_id, |x| x.placement.id) else {
            return false;
        };
        let l = &units[idx];
        l.can_act() && !l.is_broken() && crate::command::hears(u, l)
    }

    pub(super) fn gather(
        &self,
        i: usize,
        world: WorldView<'_>,
        moved: &[bool],
        seen: &[Vec<crate::perception::Sighting>],
        squad_front: Option<(f64, f64)>,
    ) -> Inputs {
        let (units, spatial, terrain, tick) =
            (world.units, world.spatial, world.terrain, world.tick);
        let u = &units[i];
        let Some(m) = u.morale.as_ref() else {
            return Inputs::default();
        };
        let spec = m.spec;
        let pos = u.nav.position;
        let faction = u.placement.faction;
        let count_friends = |radius: f64| {
            let mut n = 0usize;
            spatial.query_ally_radius(pos, radius, faction, |entry| {
                let j = entry.index();
                if j != i
                    && entry.faction == faction
                    && entry.position.distance(pos) <= radius
                    && units[j].is_combat_effective()
                {
                    n += 1;
                }
            });
            n
        };
        let allies = count_friends(spec.cohesion_radius);

        let in_cover = u
            .perception
            .primary()
            .is_some_and(|t| crate::morale::in_cover_from(terrain, u, t.position, t.body));

        let near = || {
            let threats = u.perception.threats_slice().iter();
            let fresh =
                threats.filter(|t| tick.saturating_sub(t.tick) <= TUNING.memory_expiry_ticks);
            fresh.filter(|t| t.position.distance(pos) <= spec.flank_radius)
        };
        let known = near().count();
        // Off both his squad's front and his side's: a squad may have wheeled to face one end of a
        // line that stands ahead of its side, or have turned away from its side's front altogether.
        let arc = spec.flank_arc_degrees.to_radians();
        let flanked = known >= 2
            && [Some(self.front(faction)), squad_front]
                .into_iter()
                .flatten()
                .all(|front| {
                    let toward = |t: &ThreatMemory| (t.position.x - pos.x, t.position.y - pos.y);
                    Spread::about(front, near().map(toward)).flanks(arc)
                });
        let outnumber_ratio = if known > 0 {
            known as f64 / (count_friends(spec.flank_radius) + 1) as f64
        } else {
            0.0
        };

        let quiet = tick.saturating_sub(u.perception.last_contact) as f64 * STEP
            >= spec.recovery_quiet_seconds;
        let shortage = sustainment::shortage(u.sustainment.nutrition)
            || sustainment::shortage(u.sustainment.hydration);

        let cornered = self.cornered(u, seen.get(i));

        Inputs {
            leader_present: if u.is_broken() {
                self.hears_a_leader(i, units)
            } else {
                self.leadership(i, units)
            },
            allies,
            in_cover,
            flanked,
            indoors: terrain.map.indoors(pos),
            outnumber_ratio,
            quiet,
            shortage,
            moved: moved.get(i).copied().unwrap_or(false),
            cornered,
        }
    }

    /// Broken, with a currently seen hostile near and no escape: he is held down by fire with one
    /// within `pinned_surrender_range`; or one within `surrender_range` lies across the escape
    /// bearing, or routing found no route to the edge.
    fn cornered(&self, u: &Unit, seen: Option<&Vec<crate::perception::Sighting>>) -> bool {
        let Some(m) = u.morale.as_ref() else {
            return false;
        };
        // A broken soldier in close-combat contact surrenders instead of fighting (ADR 0015 §7).
        if u.melee.contact {
            return true;
        }
        let Some(list) = seen else {
            return false;
        };
        let pos = u.nav.position;
        let no_route = u.combat.behavior == Behavior::Routing
            && u.nav.goal.is_none()
            && !m.awaiting_routing_search
            && !m.heeds_leader;
        let (ex, ey) = self.retreat_edge(u.placement.faction).direction();
        let escape_arc = m.spec.surrender_escape_arc_degrees.to_radians();
        let held_down = m.suppression >= m.spec.pinned_above;
        for s in list {
            let hostile = s.position;
            let d = hostile.distance(pos);
            if held_down && d <= m.spec.pinned_surrender_range {
                return true;
            }
            if d > m.spec.surrender_range {
                // `seen` is sorted by ascending distance.
                break;
            }
            if no_route || d <= 1e-9 {
                return true;
            }
            let (hx, hy) = ((hostile.x - pos.x) / d, (hostile.y - pos.y) / d);
            let angle = (ex * hx + ey * hy).clamp(-1.0, 1.0).acos();
            if angle <= escape_arc {
                return true;
            }
        }
        false
    }
}
