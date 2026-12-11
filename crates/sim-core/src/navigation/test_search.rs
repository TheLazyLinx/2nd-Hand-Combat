//! Test-only owning search used by the reference oracles and unit tests.

use super::*;
use crate::{definitions::default_unit_spec, terrain::TerrainCache};

#[cfg(test)]
pub(crate) struct Search {
    scratch: SearchScratch,
    pub(super) costs: Vec<f64>,
}
#[cfg(test)]
impl Search {
    pub(super) fn threat_infos(threats: &[Point]) -> Vec<ThreatInfo> {
        let body = crate::unit::Body::upright(default_unit_spec());
        threats
            .iter()
            .copied()
            .map(|position| ThreatInfo { position, body })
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
    pub(super) fn path(&self, map: &ArenaMap, goal: Point) -> Vec<Point> {
        let cache = TerrainCache::without_neighbors(map);
        self.scratch.path(cache.view(map), goal)
    }
}
