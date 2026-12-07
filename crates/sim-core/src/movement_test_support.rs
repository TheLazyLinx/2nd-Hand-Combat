//! Test-only movement entry point on a raw `&ArenaMap`, building its own terrain cache and scratch.

use super::*;
use crate::terrain::TerrainCache;

pub(crate) fn execute(units: &mut [Unit], map: &ArenaMap, tick: u32) {
    let cache = TerrainCache::new(map);
    let mut scratch = SearchScratch::new(cache.width, cache.height);
    let mut threats = Vec::new();
    let mut moved = vec![false; units.len()];
    execute_with(
        units,
        cache.view(map),
        &mut scratch,
        &mut threats,
        tick,
        &[],
        &mut moved,
    );
}
