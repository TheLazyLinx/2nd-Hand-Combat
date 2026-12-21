//! Test-only wrappers that plan and advance routes and price segments on a raw `&ArenaMap`,
//! building a `TerrainCache` and using baseline infantry metrics.

use super::*;
use crate::{definitions::default_unit_spec, terrain::TerrainCache};

impl Route {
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
            .map(|position| ThreatInfo {
                position,
                body: crate::unit::Body::upright(def),
            })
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

    /// Metres left to walk from `from`; 0 when there is no way.
    pub(crate) fn length_for_test(&self, from: Point) -> f64 {
        let mut at = from;
        let mut left = 0.0;
        for &p in &self.path[self.next..] {
            left += at.distance(p);
            at = p;
        }
        left
    }

    pub(crate) fn advance(&mut self, map: &ArenaMap, position: Point, budget: f64) -> Point {
        let cache = TerrainCache::without_neighbors(map);
        self.advance_t(cache.view(map), position, budget, default_unit_spec().speed)
    }
}

pub(super) fn weighted(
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
        .map(|position| ThreatInfo {
            position,
            body: crate::unit::Body::upright(def),
        })
        .collect();
    let params = SearchParams {
        start: a,
        unit_def: def,
        threats: &threat_infos,
        preference,
        revealed,
        coarse_risk: false,
    };
    weighted_t(cache.view(map), a, b, time, &params)
}
