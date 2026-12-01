//! Deterministic 8-neighbor weighted pathfinding (`SearchScratch`) and cached per-unit `Route`.
//!
//! Uses precomputed neighbor travel times from `TerrainCache`, generation-stamped scratch buffers
//! (zero per-search heap allocation, O(1) reset), single-goal A* in `Route::prepare`, and
//! multi-target Dijkstra with early exit for candidate scoring in `decisions`.

use crate::{definitions::UnitSpec, map, terrain::Terrain, types::*, unit::ThreatInfo};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[cfg(test)]
use crate::{definitions::default_unit_spec, terrain::TerrainCache};

#[derive(Clone, Default)]
pub(crate) struct Route {
    goal: Option<Point>,
    threats: Vec<Point>,
    revealed: bool,
    preference: Option<RoutePreference>,
    path: Vec<Point>,
    next: usize,
}

#[derive(Clone, Copy)]
struct Entry {
    priority: f64,
    cost: f64,
    index: usize,
}
impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.cost == other.cost && self.index == other.index
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .priority
            .total_cmp(&self.priority)
            .then_with(|| other.cost.total_cmp(&self.cost))
            .then_with(|| other.index.cmp(&self.index))
    }
}

/// Reusable per-battle search buffers with generation stamps for O(1) reset between searches.
#[derive(Clone)]
pub(crate) struct SearchScratch {
    width: usize,
    height: usize,
    risk_width: usize,
    gen: u32,
    cost_gen: Vec<u32>,
    closed_gen: Vec<u32>,
    costs: Vec<f64>,
    previous: Vec<usize>,
    target_gen: Vec<u32>,
    risk_gen: Vec<u32>,
    risk_cache: Vec<f64>,
    queue: BinaryHeap<Entry>,
    start: Point,
    unit_speed: f64,
    revealed: bool,
}

enum StopMode<'a, F> {
    All,
    AllTargets {
        remaining: usize,
    },
    BestTarget {
        tie_margin: f64,
        best_cost: f64,
    },
    BestMatching {
        tie_margin: f64,
        best_cost: f64,
        predicate: F,
        matches: &'a mut Vec<(Point, f64)>,
    },
    AStar {
        goal_index: usize,
        goal_center: Point,
    },
    FirstMatching {
        predicate: F,
        found: &'a mut Option<Point>,
    },
}

pub(crate) struct SearchParams<'a> {
    pub start: Point,
    pub unit_def: &'static UnitSpec,
    pub threats: &'a [ThreatInfo],
    pub preference: RoutePreference,
    pub revealed: bool,
    /// Protected cost sampled at cell centres only (no edge midpoints): about a quarter of the
    /// exposure evaluations. Used by routing searches (ADR 0016 §7 amendment, option L).
    pub coarse_risk: bool,
}

impl SearchScratch {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let len = width * height;
        let risk_width = width * 2 + 1;
        let risk_len = risk_width * (height * 2 + 1);
        Self {
            width,
            height,
            risk_width,
            gen: 0,
            cost_gen: vec![0; len],
            closed_gen: vec![0; len],
            costs: vec![f64::INFINITY; len],
            previous: vec![usize::MAX; len],
            target_gen: vec![0; len],
            risk_gen: vec![0; risk_len],
            risk_cache: vec![0.0; risk_len],
            queue: BinaryHeap::new(),
            start: Point { x: 0.0, y: 0.0 },
            unit_speed: 0.0,
            revealed: false,
        }
    }

    fn reset(
        &mut self,
        width: usize,
        height: usize,
        start: Point,
        unit_speed: f64,
        revealed: bool,
    ) {
        if self.width != width || self.height != height {
            *self = Self::new(width, height);
        }
        if self.gen == u32::MAX {
            self.cost_gen.fill(0);
            self.closed_gen.fill(0);
            self.target_gen.fill(0);
            self.risk_gen.fill(0);
            self.gen = 1;
        } else {
            self.gen += 1;
        }
        self.queue.clear();
        self.start = start;
        self.unit_speed = unit_speed;
        self.revealed = revealed;
    }

    #[inline]
    fn cost_at(&self, index: usize) -> f64 {
        if self.cost_gen[index] == self.gen {
            self.costs[index]
        } else {
            f64::INFINITY
        }
    }

    #[inline]
    fn set_cost(&mut self, index: usize, cost: f64, prev: usize) {
        self.cost_gen[index] = self.gen;
        self.costs[index] = cost;
        self.previous[index] = prev;
    }

    fn mark_targets(&mut self, terrain: Terrain<'_>, targets: &[Point]) -> usize {
        let width = terrain.cache.width;
        let height = terrain.cache.height;
        let gen = self.gen;
        let mut count = 0usize;
        for p in targets {
            if p.x < 0.0 || p.y < 0.0 {
                continue;
            }
            let x = p.x.floor() as usize;
            let y = p.y.floor() as usize;
            if x < width && y < height {
                let idx = y * width + x;
                if !terrain.cache.occupied[idx] && self.target_gen[idx] != gen {
                    self.target_gen[idx] = gen;
                    count += 1;
                }
            }
        }
        count
    }

    pub(crate) fn run_dijkstra(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        targets: Option<&[Point]>,
    ) {
        self.reset(
            terrain.cache.width,
            terrain.cache.height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 {
            return;
        }

        let stop = match targets {
            Some(targets) => {
                let remaining = self.mark_targets(terrain, targets);
                if remaining == 0 {
                    return;
                }
                StopMode::AllTargets { remaining }
            }
            None => StopMode::All,
        };

        self.seed_start(terrain, params, None, f64::INFINITY);
        self.expand(
            terrain,
            params,
            f64::INFINITY,
            f64::INFINITY,
            stop as StopMode<'_, fn(Point) -> bool>,
        );
    }

    /// Targeted Dijkstra with hard path-cost and Euclidean-radius ceilings so unreachable or
    /// distant detour targets never force a full-map expansion.
    pub(crate) fn run_dijkstra_bounded_radius(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        targets: &[Point],
        max_cost: f64,
        max_radius: f64,
    ) {
        self.reset(
            terrain.cache.width,
            terrain.cache.height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 {
            return;
        }
        let remaining = self.mark_targets(terrain, targets);
        if remaining == 0 {
            return;
        }
        self.seed_start(terrain, params, None, max_cost);
        self.expand(
            terrain,
            params,
            max_cost,
            max_radius,
            StopMode::AllTargets { remaining } as StopMode<'_, fn(Point) -> bool>,
        );
    }

    /// Targeted Dijkstra that halts as soon as all `targets` within `tie_margin` of the cheapest
    /// reachable target are settled, bounded by `max_cost` and `max_radius`.
    pub(crate) fn run_dijkstra_until_best_target(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        targets: &[Point],
        tie_margin: f64,
        max_cost: f64,
        max_radius: f64,
    ) {
        self.reset(
            terrain.cache.width,
            terrain.cache.height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 || self.mark_targets(terrain, targets) == 0 {
            return;
        }
        self.seed_start(terrain, params, None, max_cost);
        self.expand(
            terrain,
            params,
            max_cost,
            max_radius,
            StopMode::BestTarget {
                tie_margin,
                best_cost: f64::INFINITY,
            } as StopMode<'_, fn(Point) -> bool>,
        );
    }

    /// Bounded Dijkstra that evaluates `predicate` lazily only on popped cells and halts once
    /// all matching cells within `tie_margin` of the cheapest match have been settled.
    /// Mathematically identical to pre-marking matching targets, without scanning unreachable cells.
    pub(crate) fn run_dijkstra_until_best_matching<F: FnMut(Point) -> bool>(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        tie_margin: f64,
        max_cost: f64,
        predicate: F,
    ) -> Vec<(Point, f64)> {
        self.reset(
            terrain.cache.width,
            terrain.cache.height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 {
            return Vec::new();
        }
        self.seed_start(terrain, params, None, max_cost);
        let mut matches = Vec::new();
        self.expand(
            terrain,
            params,
            max_cost,
            f64::INFINITY,
            StopMode::BestMatching {
                tie_margin,
                best_cost: f64::INFINITY,
                predicate,
                matches: &mut matches,
            },
        );
        matches
    }

    /// Bounded Dijkstra that stops immediately upon popping the cheapest cell matching `predicate`.
    pub(crate) fn run_dijkstra_first_matching<F: FnMut(Point) -> bool>(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        max_cost: f64,
        predicate: F,
    ) -> Option<Point> {
        self.run_dijkstra_first_matching_radius(terrain, params, max_cost, f64::INFINITY, predicate)
    }

    /// Bounded Dijkstra with a Euclidean radius ceiling around `params.start`, halting on the
    /// cheapest cell matching `predicate`.
    pub(crate) fn run_dijkstra_first_matching_radius<F: FnMut(Point) -> bool>(
        &mut self,
        terrain: Terrain<'_>,
        params: &SearchParams<'_>,
        max_cost: f64,
        max_radius: f64,
        predicate: F,
    ) -> Option<Point> {
        self.reset(
            terrain.cache.width,
            terrain.cache.height,
            params.start,
            params.unit_def.speed,
            params.revealed,
        );
        if params.unit_def.speed <= 0.0 {
            return None;
        }
        self.seed_start(terrain, params, None, max_cost);
        let mut found = None;
        self.expand(
            terrain,
            params,
            max_cost,
            max_radius,
            StopMode::FirstMatching {
                predicate,
                found: &mut found,
            },
        );
        found
    }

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

    fn seed_start(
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
                    let cost = weighted_t(
                        terrain,
                        params.start,
                        point,
                        time,
                        params.unit_def,
                        params.threats,
                        params.preference,
                        params.revealed,
                    );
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

    fn expand<F: FnMut(Point) -> bool>(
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

    pub(crate) fn cost(&self, p: Point) -> Option<f64> {
        let index = self.index(p)?;
        let c = self.cost_at(index);
        c.is_finite().then_some(c)
    }

    fn index(&self, p: Point) -> Option<usize> {
        if p.x < 0.0 || p.y < 0.0 {
            return None;
        }
        let x = p.x.floor() as usize;
        let y = p.y.floor() as usize;
        let i = y.checked_mul(self.width)?.checked_add(x)?;
        (x < self.width && i < self.costs.len()).then_some(i)
    }

    pub(crate) fn route_with_threats(
        &self,
        terrain: Terrain<'_>,
        goal: Point,
        threats: &[ThreatInfo],
        preference: RoutePreference,
    ) -> Route {
        let mut path = self.path(terrain, goal);
        if preference == RoutePreference::Fastest {
            if let (Some(direct), Some(grid)) = (
                map::travel_time_t(terrain, self.start, goal, self.unit_speed),
                self.cost(goal),
            ) {
                if direct <= grid + 1e-9 {
                    path = vec![goal];
                }
            }
        }
        Route {
            goal: Some(goal),
            threats: threats.iter().map(|t| t.position).collect(),
            revealed: self.revealed,
            preference: Some(preference),
            path,
            next: 0,
        }
    }

    pub(crate) fn path(&self, terrain: Terrain<'_>, goal: Point) -> Vec<Point> {
        let Some(mut index) = self.index(goal) else {
            return vec![];
        };
        if !self.cost_at(index).is_finite() {
            return vec![];
        }
        let mut path = Vec::new();
        if map::travel_time_t(terrain, center(self.width, index), goal, self.unit_speed).is_none() {
            return path;
        }
        path.push(goal);
        loop {
            path.push(center(self.width, index));
            let prev = self.previous[index];
            if prev == index {
                break;
            }
            if prev == usize::MAX {
                return vec![];
            }
            index = prev;
        }
        path.reverse();
        if path.first().is_some_and(|p| p.distance(self.start) < 1e-9) {
            path.remove(0);
        }
        path
    }
}

#[cfg(test)]
pub(crate) struct Search {
    scratch: SearchScratch,
    costs: Vec<f64>,
}
#[cfg(test)]
impl Search {
    fn threat_infos(threats: &[Point]) -> Vec<ThreatInfo> {
        let def = default_unit_spec();
        threats
            .iter()
            .copied()
            .map(|position| ThreatInfo { position, def })
            .collect()
    }
    pub(crate) fn new(
        map: &ArenaMap,
        start: Point,
        threat: Option<Point>,
        preference: RoutePreference,
    ) -> Self {
        let threats: Vec<_> = threat.into_iter().collect();
        Self::with_threats(map, start, &threats, preference, false)
    }
    pub(crate) fn with_threats(
        map: &ArenaMap,
        start: Point,
        threats: &[Point],
        preference: RoutePreference,
        revealed: bool,
    ) -> Self {
        let cache = TerrainCache::new(map);
        let mut scratch = SearchScratch::new(cache.width, cache.height);
        let threat_infos = Self::threat_infos(threats);
        let params = SearchParams {
            start,
            unit_def: default_unit_spec(),
            threats: &threat_infos,
            preference,
            revealed,
            coarse_risk: false,
        };
        scratch.run_dijkstra(cache.view(map), &params, None);
        let costs = (0..scratch.costs.len())
            .map(|i| scratch.cost_at(i))
            .collect();
        Self { scratch, costs }
    }
    pub(crate) fn for_targets(
        map: &ArenaMap,
        start: Point,
        threats: &[Point],
        preference: RoutePreference,
        revealed: bool,
        targets: &[Point],
    ) -> Self {
        let cache = TerrainCache::new(map);
        let mut scratch = SearchScratch::new(cache.width, cache.height);
        let threat_infos = Self::threat_infos(threats);
        let params = SearchParams {
            start,
            unit_def: default_unit_spec(),
            threats: &threat_infos,
            preference,
            revealed,
            coarse_risk: false,
        };
        scratch.run_dijkstra(cache.view(map), &params, Some(targets));
        let costs = (0..scratch.costs.len())
            .map(|i| scratch.cost_at(i))
            .collect();
        Self { scratch, costs }
    }
    pub(crate) fn cost(&self, p: Point) -> Option<f64> {
        self.scratch.cost(p)
    }
    pub(crate) fn route(
        &self,
        map: &ArenaMap,
        goal: Point,
        threat: Option<Point>,
        preference: RoutePreference,
    ) -> Route {
        let threats: Vec<_> = threat.into_iter().collect();
        self.route_with_threats(map, goal, &threats, preference)
    }
    pub(crate) fn route_with_threats(
        &self,
        map: &ArenaMap,
        goal: Point,
        threats: &[Point],
        preference: RoutePreference,
    ) -> Route {
        let cache = TerrainCache::without_neighbors(map);
        let threat_infos = Self::threat_infos(threats);
        self.scratch
            .route_with_threats(cache.view(map), goal, &threat_infos, preference)
    }
    fn path(&self, map: &ArenaMap, goal: Point) -> Vec<Point> {
        let cache = TerrainCache::without_neighbors(map);
        self.scratch.path(cache.view(map), goal)
    }
}

#[inline]
fn center(width: usize, index: usize) -> Point {
    Point {
        x: (index % width) as f64 + 0.5,
        y: (index / width) as f64 + 0.5,
    }
}

#[allow(clippy::too_many_arguments)]
fn weighted_t(
    terrain: Terrain<'_>,
    a: Point,
    b: Point,
    time: f64,
    unit_def: &UnitSpec,
    threats: &[ThreatInfo],
    preference: RoutePreference,
    revealed: bool,
) -> f64 {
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

#[cfg(test)]
fn weighted(
    map: &ArenaMap,
    a: Point,
    b: Point,
    time: f64,
    threats: &[Point],
    preference: RoutePreference,
    revealed: bool,
) -> f64 {
    let cache = TerrainCache::without_neighbors(map);
    let def = default_unit_spec();
    let threat_infos: Vec<_> = threats
        .iter()
        .copied()
        .map(|position| ThreatInfo { position, def })
        .collect();
    weighted_t(
        cache.view(map),
        a,
        b,
        time,
        def,
        &threat_infos,
        preference,
        revealed,
    )
}

fn exposure(
    terrain: Terrain<'_>,
    p: Point,
    unit_def: &UnitSpec,
    threats: &[ThreatInfo],
    revealed: bool,
) -> f64 {
    let mut risk = 0.0_f64;
    for threat in threats {
        risk = risk.max(map::exposure_t(
            terrain,
            threat.position,
            p,
            threat.def,
            unit_def,
            revealed,
        ));
        if risk >= 1.0 {
            break;
        }
    }
    risk
}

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
        })
    }

    pub(crate) fn prepare_with(
        &mut self,
        terrain: Terrain<'_>,
        scratch: &mut SearchScratch,
        req: RouteRequest<'_>,
    ) {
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
                || (same_threat && self.revealed == req.revealed))
        {
            return;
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
                return;
            }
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

    #[cfg(test)]
    pub(crate) fn prepare(
        &mut self,
        map: &ArenaMap,
        from: Point,
        goal: Point,
        threats: &[Point],
        preference: RoutePreference,
        revealed: bool,
    ) {
        let cache = TerrainCache::new(map);
        let mut scratch = SearchScratch::new(cache.width, cache.height);
        let def = default_unit_spec();
        let threat_infos: Vec<_> = threats
            .iter()
            .copied()
            .map(|position| ThreatInfo { position, def })
            .collect();
        self.prepare_with(
            cache.view(map),
            &mut scratch,
            RouteRequest {
                from,
                goal,
                unit_def: def,
                threats: &threat_infos,
                preference,
                revealed,
                allow_threat_replan: true,
            },
        );
    }

    #[cfg(test)]
    pub(crate) fn advance(&mut self, map: &ArenaMap, position: Point, budget: f64) -> Point {
        let cache = TerrainCache::without_neighbors(map);
        self.advance_t(cache.view(map), position, budget, default_unit_spec().speed)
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

    /// Planned toward `goal` with path points still ahead.
    #[inline]
    pub(crate) fn is_following(&self, goal: Point) -> bool {
        self.goal == Some(goal) && self.next < self.path.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plans a fastest route for `def`, advances along it, then re-prepares with one more threat.
    /// Returns whether the route was replanned (its progress reset).
    fn replans_on_new_threat(def: &'static UnitSpec) -> bool {
        let mut map = ArenaMap::flat(60, 20);
        map.obstacles.push(Obstacle {
            x: 20,
            y: 0,
            width: 1,
            height: 15,
            height_metres: 2.4,
        });
        let cache = TerrainCache::new(&map);
        let terrain = cache.view(&map);
        let mut scratch = SearchScratch::new(cache.width, cache.height);
        let goal = Point { x: 50.5, y: 5.5 };
        let threat = |x: f64| ThreatInfo {
            position: Point { x, y: 18.5 },
            def,
        };
        let mut route = Route::default();
        let start = Point { x: 5.5, y: 5.5 };
        let one = [threat(40.5)];
        route.prepare_with(
            terrain,
            &mut scratch,
            RouteRequest {
                from: start,
                goal,
                unit_def: def,
                threats: &one,
                preference: RoutePreference::Fastest,
                revealed: false,
                allow_threat_replan: true,
            },
        );
        let mut pos = start;
        for _ in 0..200 {
            pos = route.advance_t(terrain, pos, 0.05, def.speed);
        }
        assert!(route.next > 0, "the soldier made progress along the route");
        let two = [threat(40.5), threat(45.5)];
        route.prepare_with(
            terrain,
            &mut scratch,
            RouteRequest {
                from: pos,
                goal,
                unit_def: def,
                threats: &two,
                preference: RoutePreference::Fastest,
                revealed: false,
                allow_threat_replan: true,
            },
        );
        route.next == 0
    }

    #[test]
    fn a_new_threat_replans_legacy_fastest_routes_but_not_1914_ones() {
        let legacy = crate::definitions::unit_spec("test-dummy").unwrap();
        assert!(replans_on_new_threat(legacy));
        assert!(!replans_on_new_threat(default_unit_spec()));
        let french = crate::definitions::unit_spec("fr-infantry-1914").unwrap();
        assert!(!replans_on_new_threat(french));
    }
    fn arena() -> ArenaMap {
        ArenaMap {
            width: 7,
            height: 5,
            surfaces: vec![Surface::Open; 35],
            elevations: vec![0.0; 48],
            obstacles: vec![],
            patrol: vec![],
        }
    }
    #[test]
    fn routes_around_wall_and_reaches_goal() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 4,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        let mut route = Search::new(&map, start, None, RoutePreference::Fastest).route(
            &map,
            goal,
            None,
            RoutePreference::Fastest,
        );
        let mut p = start;
        for _ in 0..300 {
            let next = route.advance(&map, p, 0.05);
            assert!(map::travel_time(&map, p, next).is_some());
            p = next;
        }
        assert!(p.distance(goal) < 1e-6);
    }
    #[test]
    fn targeted_search_matches_full_weighted_routes_through_detours() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 4,
            height_metres: 2.5,
        });
        map.surfaces[4 * 7 + 3] = Surface::Mud;
        let start = Point { x: 1.5, y: 1.5 };
        let targets = [Point { x: 5.5, y: 1.5 }, Point { x: 5.5, y: 3.5 }];
        let threats = [Point { x: 6.5, y: 0.5 }];
        for preference in [RoutePreference::Fastest, RoutePreference::Protected] {
            let full = Search::with_threats(&map, start, &threats, preference, false);
            let limited = Search::for_targets(&map, start, &threats, preference, false, &targets);
            for target in targets {
                assert_eq!(full.cost(target), limited.cost(target));
                assert_eq!(full.path(&map, target), limited.path(&map, target));
            }
        }
    }
    #[test]
    fn nearby_target_does_not_expand_the_whole_large_map() {
        let map = ArenaMap::flat(128, 128);
        let start = Point { x: 57.5, y: 55.5 };
        let goal = Point { x: 61.5, y: 55.5 };
        let search =
            Search::for_targets(&map, start, &[], RoutePreference::Fastest, false, &[goal]);
        assert!(search.cost(goal).is_some());
        assert!(search.costs.iter().filter(|cost| cost.is_finite()).count() < 200);
    }
    #[test]
    fn targeted_search_explores_all_reachable_cells_for_unreachable_target() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 5,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let targets = [Point { x: 2.5, y: 1.5 }, Point { x: 5.5, y: 1.5 }];
        let full = Search::with_threats(&map, start, &[], RoutePreference::Fastest, false);
        let limited =
            Search::for_targets(&map, start, &[], RoutePreference::Fastest, false, &targets);
        for target in targets {
            assert_eq!(full.cost(target), limited.cost(target));
        }
    }
    #[test]
    fn weighted_search_prefers_faster_surface() {
        let mut map = arena();
        for x in 1..6 {
            map.surfaces[2 * 7 + x] = Surface::Mud;
        }
        let start = Point { x: 0.5, y: 2.5 };
        let goal = Point { x: 6.5, y: 2.5 };
        let search = Search::new(&map, start, None, RoutePreference::Fastest);
        assert!(search.cost(goal).unwrap() < map::travel_time(&map, start, goal).unwrap());
    }
    #[test]
    fn unreachable_goal_has_no_route() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 5,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        assert!(Search::new(&map, start, None, RoutePreference::Fastest)
            .cost(goal)
            .is_none());
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    #[test]
    fn small_threat_movement_keeps_route_progress() {
        let map = ArenaMap {
            width: 7,
            height: 5,
            surfaces: vec![Surface::Open; 35],
            elevations: vec![0.0; 48],
            obstacles: vec![Obstacle {
                x: 3,
                y: 0,
                width: 1,
                height: 4,
                height_metres: 2.5,
            }],
            patrol: vec![],
        };
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        let mut route = Route::default();
        route.prepare(
            &map,
            start,
            goal,
            &[Point { x: 6.5, y: 1.5 }],
            RoutePreference::Protected,
            false,
        );
        let p = route.advance(&map, start, 0.8);
        let remaining = route.path[route.next..].to_vec();
        route.prepare(
            &map,
            p,
            goal,
            &[Point { x: 6.4, y: 1.5 }],
            RoutePreference::Protected,
            false,
        );
        assert_eq!(&route.path[route.next..], remaining.as_slice());
        assert!(route.advance(&map, p, 0.1).distance(p) > 0.0);
    }
}

#[cfg(test)]
mod preference_tests {
    use super::*;
    #[test]
    fn firing_reveal_increases_route_risk_through_vegetation() {
        let mut map = ArenaMap::flat(120, 4);
        map.surfaces.fill(Surface::Woodland);
        let enemy = Point { x: 1.5, y: 1.5 };
        // 104 m through Woodland (x3 = 312 > 300 m spotting) conceals until revealed.
        let start = Point { x: 105.5, y: 1.5 };
        let end = Point { x: 106.5, y: 1.5 };
        let time = map::travel_time(&map, start, end).unwrap();
        let concealed = weighted(
            &map,
            start,
            end,
            time,
            &[enemy],
            RoutePreference::Protected,
            false,
        );
        let revealed = weighted(
            &map,
            start,
            end,
            time,
            &[enemy],
            RoutePreference::Protected,
            true,
        );
        assert_eq!(concealed, time);
        assert!(revealed > concealed);
    }
    #[test]
    fn second_known_threat_changes_protected_route() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let north = Point { x: 7.5, y: 0.5 };
        let south = Point { x: 7.5, y: 9.5 };
        let mut one =
            Search::with_threats(&map, start, &[north], RoutePreference::Protected, false)
                .route_with_threats(&map, goal, &[north], RoutePreference::Protected);
        let mut both = Search::with_threats(
            &map,
            start,
            &[north, south],
            RoutePreference::Protected,
            false,
        )
        .route_with_threats(&map, goal, &[north, south], RoutePreference::Protected);
        let one_pos = one.advance(&map, start, 1.5);
        let both_pos = both.advance(&map, start, 1.5);
        assert!(
            one_pos.distance(both_pos) > 0.5,
            "one={one_pos:?} both={both_pos:?}"
        );
    }
    #[test]
    fn protected_route_uses_less_exposed_path() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let enemy = Point { x: 7.5, y: 0.5 };
        let mut fast = Search::new(&map, start, Some(enemy), RoutePreference::Fastest).route(
            &map,
            goal,
            Some(enemy),
            RoutePreference::Fastest,
        );
        let mut safe = Search::new(&map, start, Some(enemy), RoutePreference::Protected).route(
            &map,
            goal,
            Some(enemy),
            RoutePreference::Protected,
        );
        let measure = |route: &mut Route| {
            let mut p = start;
            let mut exposure = 0.0;
            let mut steps = 0;
            while p.distance(goal) > 0.001 && steps < 400 {
                p = route.advance(&map, p, 0.05);
                if map::detectable(&map, enemy, p, false) {
                    exposure += 0.05 * map::shot_fraction(&map, enemy, p);
                }
                steps += 1;
            }
            assert!(p.distance(goal) < 0.001);
            (steps, exposure)
        };
        let (fast_steps, fast_exposure) = measure(&mut fast);
        let (safe_steps, safe_exposure) = measure(&mut safe);
        assert!(safe_steps > fast_steps);
        assert!(safe_exposure < fast_exposure);
    }
}

#[cfg(test)]
mod coarse_risk_tests {
    use super::*;

    /// Coarse risk (cell centres only, option L) still steers a protected route behind cover.
    #[test]
    fn coarse_protected_search_still_routes_behind_cover() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let cache = TerrainCache::new(&map);
        let terrain = cache.view(&map);
        let def = default_unit_spec();
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let enemy = Point { x: 7.5, y: 0.5 };
        let threats = [ThreatInfo {
            position: enemy,
            def,
        }];
        let exposure_along = |preference: RoutePreference, coarse_risk: bool| {
            let mut scratch = SearchScratch::new(cache.width, cache.height);
            let params = SearchParams {
                start,
                unit_def: def,
                threats: &threats,
                preference,
                revealed: false,
                coarse_risk,
            };
            scratch.run_astar(terrain, &params, goal);
            let mut route = scratch.route_with_threats(terrain, goal, &threats, preference);
            let (mut p, mut exposure) = (start, 0.0);
            for _ in 0..400 {
                p = route.advance(&map, p, 0.05);
                if map::detectable(&map, enemy, p, false) {
                    exposure += 0.05 * map::shot_fraction(&map, enemy, p);
                }
            }
            assert!(p.distance(goal) < 0.001, "reaches the goal");
            exposure
        };
        let fastest = exposure_along(RoutePreference::Fastest, false);
        let fine = exposure_along(RoutePreference::Protected, false);
        let coarse = exposure_along(RoutePreference::Protected, true);
        assert!(fine < fastest, "fine {fine} vs fastest {fastest}");
        assert!(coarse < fastest, "coarse {coarse} vs fastest {fastest}");
    }
}
