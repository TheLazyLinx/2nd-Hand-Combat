//! Test-only spotting entry points on a raw `&ArenaMap`: a full pairwise pass for one observer.

use super::*;
use crate::{spatial::SpatialGrid, terrain::TerrainCache, types::ArenaMap};

pub(crate) fn observe_all(units: &[Unit], map: &ArenaMap, index: usize, tick: u32) -> Vec<usize> {
    let cache = TerrainCache::without_neighbors(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut out = Vec::new();
    // A sampled pass: every pair is checked fresh (a full pairwise scan).
    observe_all_with_grid(
        WorldView {
            units,
            spatial: &spatial,
            terrain: cache.view(map),
            tick,
        },
        index,
        &[],
        true,
        &mut SightMarks::default(),
        &mut out,
    );
    out.into_iter().map(|s| s.index).collect()
}

pub(crate) fn observe(units: &[Unit], map: &ArenaMap, index: usize, tick: u32) -> Option<usize> {
    observe_all(units, map, index, tick).first().copied()
}
