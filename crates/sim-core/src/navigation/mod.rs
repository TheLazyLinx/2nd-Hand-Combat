//! Deterministic 8-neighbor weighted pathfinding (`SearchScratch`) and cached per-unit `Route`.
//!
//! Uses precomputed neighbor travel times from `TerrainCache`, generation-stamped scratch buffers
//! (zero per-search heap allocation, O(1) reset), single-goal A* in `Route::prepare`, and
//! multi-target Dijkstra with early exit for candidate scoring in `decisions`. `mod.rs` holds the
//! scratch buffers and path reconstruction; `dijkstra.rs` the multi-target searches; `astar.rs`
//! the single-goal search, node expansion, and protected route cost; `route.rs` per-unit route
//! planning and advancement; `route_budget.rs` how much of that planning one tick does; `test_search.rs` the owning `Search` the oracles compare against.

use crate::{
    definitions::UnitSpec,
    map,
    terrain::Terrain,
    types::*,
    unit::{Body, ThreatInfo},
};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

mod astar;
mod dijkstra;
mod route;
mod route_budget;
#[cfg(test)]
mod test_search;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
use test_support::*;

use astar::*;
pub(crate) use route::*;
pub(crate) use route_budget::RouteBudget;
#[cfg(test)]
pub(crate) use test_search::*;

#[derive(Clone, Default)]
pub(crate) struct Route {
    goal: Option<Point>,
    threats: Vec<Point>,
    revealed: bool,
    preference: Option<RoutePreference>,
    path: Vec<Point>,
    next: usize,
    /// Shells changed ground this route depends on: plan it again (`note_changed`).
    stale: bool,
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
    /// Kept from search to search and from tick to tick.
    pub(crate) budget: RouteBudget,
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
            budget: RouteBudget::default(),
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
            let budget = std::mem::take(&mut self.budget);
            *self = Self::new(width, height);
            self.budget = budget;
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
}

impl SearchScratch {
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
            stale: false,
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
