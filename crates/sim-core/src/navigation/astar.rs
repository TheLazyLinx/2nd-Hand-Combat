//! Single-goal A* over `SearchScratch`, the shared node expansion, and the protected route cost
//! (travel time weighted by exposure to known threats).

use super::*;

impl SearchScratch {
    /// Single-goal A* using an admissible Euclidean heuristic (`2.5×` closed-list weighted when
    /// `params.coarse_risk` is set on Protected routes so long-range queries stay focused without
    /// expanding the whole map behind cover).
    pub(crate) fn run_astar(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        goal: Point,
    ) {
        let width = terrain.cache.width;
        let height = terrain.cache.height;
        self.reset(
            width,
            height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 {
            return;
        }

        let Some(goal_index) = self.index(goal) else {
            return;
        };
        if terrain.cache.occupied[goal_index]
            || map::travel_time_t(
                terrain,
                center(width, goal_index),
                goal,
                params.unit_def.speed,
            )
            .is_none()
        {
            return;
        }
        let goal_center = center(width, goal_index);
        self.seed_start(terrain, params, Some(goal_center), f64::INFINITY);
        self.expand(
            terrain,
            params,
            f64::INFINITY,
            f64::INFINITY,
            StopMode::AStar {
                goal_index,
                goal_center,
            } as StopMode<'_, fn(Point) -> bool>,
        );
    }

    pub(super) fn seed_start(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        heuristic_goal: Option<Point>,
        max_cost: f64,
    ) {
        let width = terrain.cache.width;
        let height = terrain.cache.height;
        let unit_speed = params.unit_def.speed;
        let max_speed = terrain.cache.max_speed_multiplier * unit_speed;
        let h_weight = if params.coarse_risk
            && params.preference == RoutePreference::Protected
            && !params.threats.is_empty()
        {
            2.5
        } else {
            1.0
        };
        let sx = params.start.x.floor() as i32;
        let sy = params.start.y.floor() as i32;
        for y in (sy - 1)..=(sy + 1) {
            for x in (sx - 1)..=(sx + 1) {
                if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                    continue;
                }
                let index = y as usize * width + x as usize;
                if terrain.cache.occupied[index] {
                    continue;
                }
                let point = center(width, index);
                if let Some(time) = map::travel_time_t(terrain, params.start, point, unit_speed) {
                    let cost = weighted_t(terrain, params.start, point, time, params);
                    if cost > max_cost {
                        continue;
                    }
                    let h =
                        heuristic_goal.map_or(0.0, |g| point.distance(g) / max_speed * h_weight);
                    self.set_cost(index, cost, index);
                    self.queue.push(Entry {
                        priority: cost + h,
                        cost,
                        index,
                    });
                }
            }
        }
    }

    pub(super) fn expand<F: FnMut(Point) -> bool>(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        max_cost: f64,
        max_radius: f64,
        mut stop: StopMode<'_, F>,
    ) {
        let width = self.width;
        let risk_width = self.risk_width;
        let gen = self.gen;
        let use_risk =
            params.preference == RoutePreference::Protected && !params.threats.is_empty();
        let dir_offsets = terrain.cache.dir_offsets;
        let inv_speed = 1.0 / params.unit_def.speed;
        let max_speed = terrain.cache.max_speed_multiplier * params.unit_def.speed;
        let h_weight = if params.coarse_risk && use_risk {
            2.5
        } else {
            1.0
        };
        let max_radius_sq = if max_radius.is_finite() {
            max_radius * max_radius
        } else {
            f64::INFINITY
        };
        let origin = params.start;

        while let Some(Entry { cost, index, .. }) = self.queue.pop() {
            if cost > self.cost_at(index) {
                continue;
            }
            if h_weight > 1.0 {
                if self.closed_gen[index] == gen {
                    continue;
                }
                self.closed_gen[index] = gen;
            }
            if cost > max_cost {
                break;
            }
            self.budget.count_cell();
            let from = center(width, index);
            match &mut stop {
                StopMode::All => {}
                StopMode::AStar { goal_index, .. } => {
                    if index == *goal_index {
                        break;
                    }
                }
                StopMode::AllTargets { remaining } => {
                    if self.target_gen[index] == gen {
                        self.target_gen[index] = 0;
                        *remaining -= 1;
                        if *remaining == 0 {
                            break;
                        }
                    }
                }
                StopMode::BestTarget {
                    tie_margin,
                    best_cost,
                } => {
                    if cost > *best_cost + *tie_margin {
                        break;
                    }
                    if self.target_gen[index] == gen {
                        *best_cost = best_cost.min(cost);
                    }
                }
                StopMode::BestMatching {
                    tie_margin,
                    best_cost,
                    predicate,
                    matches,
                } => {
                    if cost > *best_cost + *tie_margin {
                        break;
                    }
                    if predicate(from) {
                        *best_cost = best_cost.min(cost);
                        matches.push((from, cost));
                    }
                }
                StopMode::FirstMatching { predicate, found } => {
                    if predicate(from) {
                        **found = Some(from);
                        break;
                    }
                }
            }

            let astar_goal = match &stop {
                StopMode::AStar { goal_center, .. } => Some(*goal_center),
                _ => None,
            };
            let effective_cap = match &stop {
                StopMode::BestTarget {
                    tie_margin,
                    best_cost,
                }
                | StopMode::BestMatching {
                    tie_margin,
                    best_cost,
                    ..
                } if best_cost.is_finite() => max_cost.min(*best_cost + *tie_margin),
                _ => max_cost,
            };

            let distances = terrain.cache.neighbor_distances(index);
            for (dir, &dist) in distances.iter().enumerate() {
                if !dist.is_finite() {
                    continue;
                }
                let time = dist * inv_speed;
                let next = (index as isize + dir_offsets[dir]) as usize;
                if h_weight > 1.0 && self.closed_gen[next] == gen {
                    continue;
                }
                let existing = self.cost_at(next);
                if cost + time + 1e-10 >= existing || cost + time > effective_cap {
                    continue;
                }
                let to = center(width, next);
                if max_radius_sq.is_finite() {
                    let dx = to.x - origin.x;
                    let dy = to.y - origin.y;
                    if dx * dx + dy * dy > max_radius_sq {
                        continue;
                    }
                }
                let edge_cost = if use_risk {
                    let mut risk = 0.0_f64;
                    let mid = Point {
                        x: (from.x + to.x) * 0.5,
                        y: (from.y + to.y) * 0.5,
                    };
                    let samples = [from, mid, to];
                    let samples: &[Point] = if params.coarse_risk {
                        &[from, to]
                    } else {
                        &samples
                    };
                    for &p in samples {
                        let key = (p.y * 2.0) as usize * risk_width + (p.x * 2.0) as usize;
                        let value = if self.risk_gen[key] == gen {
                            self.risk_cache[key]
                        } else {
                            let v = exposure(
                                terrain,
                                p,
                                params.unit_def,
                                params.threats,
                                params.revealed,
                            );
                            self.risk_gen[key] = gen;
                            self.risk_cache[key] = v;
                            v
                        };
                        risk = risk.max(value);
                        if risk >= 1.0 {
                            break;
                        }
                    }
                    time * (1.0 + 2.0 * risk)
                } else {
                    time
                };
                let candidate = cost + edge_cost;
                if candidate <= effective_cap && candidate + 1e-10 < existing {
                    self.set_cost(next, candidate, index);
                    let h = astar_goal.map_or(0.0, |g| to.distance(g) / max_speed * h_weight);
                    self.queue.push(Entry {
                        priority: candidate + h,
                        cost: candidate,
                        index: next,
                    });
                }
            }
        }
    }
}

#[inline]
pub(super) fn center(width: usize, index: usize) -> Point {
    Point {
        x: (index % width) as f64 + 0.5,
        y: (index / width) as f64 + 0.5,
    }
}

/// Travel time from `a` to `b` weighted by the worst exposure along the step, for the unit,
/// threats, and preference in `params` (its `start` and `coarse_risk` play no part).
pub(super) fn weighted_t(
    terrain: Terrain<'_>,
    a: Point,
    b: Point,
    time: f64,
    params: &SearchParams<'_>,
) -> f64 {
    let SearchParams {
        unit_def,
        threats,
        preference,
        revealed,
        ..
    } = *params;
    if preference == RoutePreference::Fastest || threats.is_empty() {
        return time;
    }
    let risk = [
        a,
        Point {
            x: (a.x + b.x) * 0.5,
            y: (a.y + b.y) * 0.5,
        },
        b,
    ]
    .into_iter()
    .map(|p| exposure(terrain, p, unit_def, threats, revealed))
    .fold(0.0_f64, f64::max);
    time * (1.0 + 2.0 * risk)
}

pub(super) fn exposure(
    terrain: Terrain<'_>,
    p: Point,
    unit_def: &'static UnitSpec,
    threats: &[ThreatInfo],
    revealed: bool,
) -> f64 {
    let mut risk = 0.0_f64;
    for threat in threats {
        risk = risk.max(map::exposure_t(
            terrain,
            threat.position,
            p,
            threat.body,
            Body::upright(unit_def),
            revealed,
        ));
        if risk >= 1.0 {
            break;
        }
    }
    risk
}
