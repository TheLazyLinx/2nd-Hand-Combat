//! Per-unit morale inputs gathered each tick (ADR 0014 §4): leadership, cohesion, cover,
//! flanking/outnumbering from known (`Seen`/`Reported`) threats only, quiet time, sustenance,
//! movement, and the cornered-surrender check against currently seen hostiles.

use super::MoraleSystem;
use crate::{
    definitions::{STEP, TUNING},
    map,
    spatial::SpatialGrid,
    sustainment,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

#[derive(Default)]
pub(super) struct Inputs {
    pub leader_present: bool,
    pub allies: usize,
    pub in_cover: bool,
    pub flanked: bool,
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
        l.can_act()
            && !l.is_broken()
            && l.nav.position.distance(u.nav.position)
                <= crate::morale::noise::effective_voice_range(u, l)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn gather(
        &self,
        i: usize,
        units: &[Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        tick: u32,
        moved: &[bool],
        seen: &[Vec<crate::perception::Sighting>],
    ) -> Inputs {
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

        let in_cover = u.perception.primary().is_some_and(|t| {
            1.0 - map::shot_fraction_t(terrain, t.position, pos, t.def, u.def)
                >= spec.cover_protection_threshold
        });

        let mut bearings = [0.0_f64; 32];
        let mut known = 0usize;
        for t in u.perception.threats_slice() {
            if tick.saturating_sub(t.tick) > TUNING.memory_expiry_ticks
                || t.position.distance(pos) > spec.flank_radius
            {
                continue;
            }
            if known < bearings.len() {
                bearings[known] = (t.position.y - pos.y).atan2(t.position.x - pos.x);
            }
            known += 1;
        }
        let flanked = known >= 2
            && enclosing_arc(&mut bearings[..known.min(32)]) > spec.flank_arc_degrees.to_radians();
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
            leader_present: self.leadership(i, units),
            allies,
            in_cover,
            flanked,
            outnumber_ratio,
            quiet,
            shortage,
            moved: moved.get(i).copied().unwrap_or(false),
            cornered,
        }
    }

    /// Broken, a currently seen hostile within `surrender_range`, and no escape: either any
    /// seen hostile inside `surrender_range` lies across the escape bearing, or routing found
    /// no route to the edge.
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
            && !m.awaiting_routing_search;
        let (ex, ey) = self.retreat_edge(u.placement.faction).direction();
        let escape_arc = m.spec.surrender_escape_arc_degrees.to_radians();
        for s in list {
            let hostile = s.position;
            let d = hostile.distance(pos);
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

/// Smallest arc (radians) containing all bearings: `2π` minus the largest angular gap.
fn enclosing_arc(bearings: &mut [f64]) -> f64 {
    bearings.sort_by(|a, b| a.total_cmp(b));
    let n = bearings.len();
    let mut max_gap = bearings[0] + std::f64::consts::TAU - bearings[n - 1];
    for w in bearings.windows(2) {
        max_gap = max_gap.max(w[1] - w[0]);
    }
    std::f64::consts::TAU - max_gap
}
