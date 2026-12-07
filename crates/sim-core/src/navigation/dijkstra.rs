//! Multi-target Dijkstra searches over `SearchScratch`: full, radius-bounded, and early-exit
//! variants for candidate scoring.

use super::*;

impl SearchScratch {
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
}
