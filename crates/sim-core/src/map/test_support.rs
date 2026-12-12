//! Test-only wrappers over the terrain queries for standalone tests on a raw `&ArenaMap`: each
//! builds a `TerrainCache` and uses baseline infantry metrics.

use super::*;
use crate::terrain::TerrainCache;

pub(crate) fn blocked(m: &ArenaMap, p: Point) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    blocked_t(cache.view(m), p)
}

pub(crate) fn visible(m: &ArenaMap, a: Point, b: Point, ah: f64, bh: f64) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    visible_t(cache.view(m), a, b, ah, bh)
}

pub(crate) fn clear(m: &ArenaMap, a: Point, b: Point) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    clear_t(cache.view(m), a, b, unit, unit)
}

pub(crate) fn shot_fraction(m: &ArenaMap, a: Point, b: Point) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    shot_fraction_t(cache.view(m), a, b, unit, unit)
}

pub(crate) fn spotting_cost(m: &ArenaMap, a: Point, b: Point) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    spotting_cost_t(cache.view(m), a, b, unit, unit)
}

pub(crate) fn detectable(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    detectable_t(
        cache.view(m),
        a,
        b,
        unit,
        unit.spotting_range(),
        unit,
        revealed,
    )
}

pub(crate) fn exposure(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    exposure_t(cache.view(m), a, b, unit, unit, revealed)
}

pub(crate) fn exposed(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = Body::upright(crate::definitions::default_unit_spec());
    exposed_t(cache.view(m), a, b, unit, unit, revealed)
}

pub(crate) fn travel_time(m: &ArenaMap, a: Point, b: Point) -> Option<f64> {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    travel_time_t(cache.view(m), a, b, unit.speed)
}

pub(crate) fn advance_toward(m: &ArenaMap, a: Point, b: Point, budget: f64) -> (Point, f64) {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    advance_toward_t(cache.view(m), a, b, budget, unit.speed)
}

pub(crate) fn movement_multiplier(m: &ArenaMap, a: Point, b: Point) -> f64 {
    multiplier(m, a, b)
}
