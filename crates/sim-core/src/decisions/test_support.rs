//! Test-only decision entry points: `decide` builds its own terrain cache and search scratch, and
//! `decide_with` returns only the decision without compliance events.

use super::*;
use crate::terrain::TerrainCache;

pub(crate) fn decide(
    input: &DecisionInput<'_>,
    map: &ArenaMap,
    patrol_direction: PatrolDirection,
) -> Decision {
    let cache = TerrainCache::new(map);
    let mut scratch = SearchScratch::new(cache.width, cache.height);
    let mut threats = Vec::new();
    decide_with(
        input,
        cache.view(map),
        &mut scratch,
        &mut threats,
        patrol_direction,
    )
}

pub(crate) fn decide_with(
    input: &DecisionInput<'_>,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats_buf: &mut Vec<ThreatInfo>,
    patrol_direction: PatrolDirection,
) -> Decision {
    decide_with_compliance(input, terrain, scratch, threats_buf, patrol_direction).decision
}
