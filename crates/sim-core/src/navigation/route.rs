//! Per-unit cached `Route`: planning (direct fastest shortcut, A*, protected search) and
//! advancing along waypoints within a step budget.

use super::*;
use crate::changed_ground::ChangedGround;

/// A way round a building passes close to it, so a fallen wall may shorten any route this near.
const DETOUR_METRES: f64 = SIDE as f64;

pub(crate) struct RouteRequest<'a> {
    pub from: Point,
    pub goal: Point,
    pub unit_def: &'static UnitSpec,
    pub threats: &'a [ThreatInfo],
    pub preference: RoutePreference,
    pub revealed: bool,
    /// When `false` and the route is already actively following `goal` with the same `preference`,
    /// defer threat/reveal-triggered replans until the soldier's staggered replan tick.
    pub allow_threat_replan: bool,
}

impl Route {
    /// Exact fast path for `RoutePreference::Fastest`: if the direct segment achieves the global
    /// Euclidean travel-time lower bound (`dist / (max_speed_multiplier * speed)`), no grid route
    /// can beat it, so skip the A* search and emit `[goal]` directly.
    pub(crate) fn direct_optimal_fastest_route(
        terrain: Terrain<'_>,
        from: Point,
        goal: Point,
        unit_speed: f64,
        threats: &[ThreatInfo],
        revealed: bool,
    ) -> Option<Route> {
        if unit_speed <= 0.0 {
            return None;
        }
        let width = terrain.cache.width;
        let height = terrain.cache.height;
        if from.x < 0.0 || from.y < 0.0 || goal.x < 0.0 || goal.y < 0.0 {
            return None;
        }
        let fx = from.x.floor() as usize;
        let fy = from.y.floor() as usize;
        let gx = goal.x.floor() as usize;
        let gy = goal.y.floor() as usize;
        if fx >= width || fy >= height || gx >= width || gy >= height {
            return None;
        }
        let from_index = fy * width + fx;
        let goal_index = gy * width + gx;
        if terrain.cache.occupied[from_index] || terrain.cache.occupied[goal_index] {
            return None;
        }
        let direct = map::travel_time_t(terrain, from, goal, unit_speed)?;
        let lower_bound = from.distance(goal) / (terrain.cache.max_speed_multiplier * unit_speed);
        if direct > lower_bound + 1e-9 {
            return None;
        }
        map::travel_time_t(terrain, from, center(width, from_index), unit_speed)?;
        map::travel_time_t(terrain, center(width, goal_index), goal, unit_speed)?;
        Some(Route {
            goal: Some(goal),
            threats: threats.iter().map(|t| t.position).collect(),
            revealed,
            preference: Some(RoutePreference::Fastest),
            path: vec![goal],
            next: 0,
            stale: false,
        })
    }

    /// Plans the way to `req.goal` unless this route still serves. Returns false when that takes a
    /// search this tick has no allowance left for (`RouteBudget`): the route stays as it was.
    pub(crate) fn prepare_with(
        &mut self,
        terrain: Terrain<'_>,
        scratch: &mut SearchScratch,
        req: RouteRequest<'_>,
    ) -> bool {
        let coarse = req.preference == RoutePreference::Protected
            && req.unit_def.tactics.reposition_sample_spacing > 0.0;
        let threat_limit = req.unit_def.tactics.reposition_threat_limit;
        let active_threats: std::borrow::Cow<'_, [ThreatInfo]> =
            if coarse && threat_limit > 0 && req.threats.len() > threat_limit {
                let mut nearest = req.threats.to_vec();
                nearest.sort_by(|a, b| {
                    a.position
                        .distance(req.from)
                        .total_cmp(&b.position.distance(req.from))
                });
                nearest.truncate(threat_limit);
                std::borrow::Cow::Owned(nearest)
            } else {
                std::borrow::Cow::Borrowed(req.threats)
            };
        // Threats do not enter fastest-route costs; units whose tactics say so skip the threat
        // comparison for fastest routes (option M). Legacy tactics always compare.
        let ignore_threats = req.preference == RoutePreference::Fastest
            && req.unit_def.tactics.fastest_route_ignores_threats;
        let same_threat = ignore_threats
            || self.threats.len() == active_threats.len()
                && self
                    .threats
                    .iter()
                    .zip(active_threats.iter())
                    .all(|(a, b)| {
                        a.distance(b.position) < req.unit_def.tactics.threat_moved_distance
                    });
        if self.goal == Some(req.goal)
            && self.preference == Some(req.preference)
            && ((!req.allow_threat_replan && self.is_following(req.goal))
                || (same_threat && self.revealed == req.revealed && !self.stale))
        {
            return true;
        }
        if req.preference == RoutePreference::Fastest {
            if let Some(direct_route) = Self::direct_optimal_fastest_route(
                terrain,
                req.from,
                req.goal,
                req.unit_def.speed,
                &active_threats,
                req.revealed,
            ) {
                *self = direct_route;
                return true;
            }
        }
        if !scratch.budget.allows() {
            return false;
        }
        let params = SearchParams {
            start: req.from,
            unit_def: req.unit_def,
            threats: &active_threats,
            preference: req.preference,
            revealed: req.revealed,
            coarse_risk: coarse,
        };
        scratch.run_astar(terrain, &params, req.goal);
        *self = scratch.route_with_threats(terrain, req.goal, &active_threats, req.preference);
        true
    }

    pub(crate) fn advance_t(
        &mut self,
        terrain: Terrain<'_>,
        mut position: Point,
        mut budget: f64,
        base_speed: f64,
    ) -> Point {
        while self.next < self.path.len() && budget > 1e-10 {
            let target = self.path[self.next];
            let (next, used) = map::advance_toward_t(terrain, position, target, budget, base_speed);
            position = next;
            budget -= used;
            if position.distance(target) < 1e-7 {
                self.next += 1;
            } else {
                break;
            }
        }
        position
    }

    /// Marks this route stale if `ground` can alter it for a man at `from`: the rest of his way
    /// crosses it, a sight line that a protected way was planned around does, or a wall that came
    /// down there may have opened a way.
    pub(crate) fn note_changed(&mut self, from: Point, ground: &ChangedGround) {
        if self.goal.is_none() {
            return;
        }
        let near = ground.widened(if ground.opened { DETOUR_METRES } else { 0.0 });
        let threats = match self.preference {
            Some(RoutePreference::Protected) => self.threats.as_slice(),
            _ => &[],
        };
        let mut at = from;
        let crossed = self.path[self.next..].iter().any(|&p| {
            let leg = near.crosses(at, p);
            at = p;
            leg || threats.iter().any(|&t| ground.crosses(t, p))
        });
        let unreachable = self.path.is_empty();
        self.stale |= crossed || (unreachable && ground.opened);
    }

    /// Shells changed ground this route depends on since it was planned.
    #[inline]
    pub(crate) fn is_stale(&self) -> bool {
        self.stale
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Planned with the `Protected` preference.
    #[cfg(test)]
    #[inline]
    pub(crate) fn is_protected(&self) -> bool {
        self.preference == Some(RoutePreference::Protected)
    }

    /// The rest of the way keeps within `radius` of `center`.
    pub(crate) fn stays_within(&self, center: Point, radius: f64) -> bool {
        self.path[self.next..]
            .iter()
            .all(|p| p.distance(center) <= radius)
    }

    /// The straight legs of the rest of the way, walked from `from`.
    pub(crate) fn legs(&self, from: Point) -> impl Iterator<Item = (Point, Point)> + '_ {
        let ahead = &self.path[self.next..];
        let starts = std::iter::once(from).chain(ahead.iter().copied());
        starts.zip(ahead.iter().copied())
    }

    /// Planned toward `goal` with path points still ahead.
    #[inline]
    pub(crate) fn is_following(&self, goal: Point) -> bool {
        self.goal == Some(goal) && self.next < self.path.len()
    }
}
