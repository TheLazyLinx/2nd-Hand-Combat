//! Test-only spotting entry points on a raw `&ArenaMap`: a full pairwise pass for one observer.

use super::*;
use crate::{
    spatial::SpatialGrid,
    terrain::TerrainCache,
    types::{is_hostile, ArenaMap},
};

impl SightMarks {
    /// Sight state in which every observer has just identified every hostile where he stands, for
    /// fixtures that test detection rather than identification (`recognition.rs`): a detected
    /// man is then recognised at once, as a fully alert observer who knows him would.
    pub(crate) fn identified_for_test(units: &[Unit], tick: u32) -> Self {
        let mut marks = Self::default();
        let (_, recognition) = marks.split(units.len());
        for (rec, u) in recognition.iter_mut().zip(units) {
            for (j, t) in units.iter().enumerate() {
                if is_hostile(u.placement.faction, t.placement.faction) {
                    rec.identify(j, t.nav.position, tick);
                }
            }
        }
        marks
    }

    /// Has observer `i` identify unit `j` at `position` on `tick`.
    pub(crate) fn identify_for_test(
        &mut self,
        units: usize,
        i: usize,
        j: usize,
        position: Point,
        tick: u32,
    ) {
        self.identify(units, i, j, position, tick);
    }
}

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
        &mut SightMarks::identified_for_test(units, tick),
        &mut out,
    );
    out.into_iter().map(|s| s.index).collect()
}

pub(crate) fn observe(units: &[Unit], map: &ArenaMap, index: usize, tick: u32) -> Option<usize> {
    observe_all(units, map, index, tick).first().copied()
}
