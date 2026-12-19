//! Test-only combat entry points on a raw `&ArenaMap`: one combat stage with fresh observations,
//! no morale, formation, or mount systems, and suppression pads derived from the units' specs.

use super::*;
use crate::terrain::TerrainCache;

pub(crate) fn execute(units: &mut [Unit], map: &ArenaMap, rng: &mut u64, tick: u32) {
    let mut impacts = Vec::new();
    execute_recording(units, map, rng, tick, &mut impacts);
}

pub(crate) fn execute_recording(
    units: &mut [Unit],
    map: &ArenaMap,
    rng: &mut u64,
    tick: u32,
    impacts: &mut Vec<ImpactEvent>,
) {
    let cache = TerrainCache::without_neighbors(map);
    let terrain = cache.view(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    let pre = vec![Vec::new(); units.len()];
    let moved = vec![true; units.len()];
    let mut post = vec![Vec::new(); units.len()];
    let pads = test_pads(units);
    let melee_radius = crate::melee::query_radius(units);
    // Observers who already know every man: these fixtures test detection and fire, not
    // identification (`recognition.rs`).
    let mut sight_marks = perception::SightMarks::identified_for_test(units, tick);
    execute_with_context(
        CombatStage {
            scratch: &mut CombatScratch::default(),
            units,
            spatial: &mut spatial,
            terrain,
            rng,
            tick,
            pre_observations: &pre,
            moved: &moved,
            observations: &mut post,
            sight_marks: &mut sight_marks,
            impacts,
            shot_log: None,
            pads,
            melee_radius,
            morale: None,
            formations: None,
            mounts: None,
            compliance_out: &mut Vec::new(),
        },
        &mut crate::battle::NoopTimer,
    );
}

/// Suppression pads matching `MoraleSystem::pads` for direct combat tests.
pub(crate) fn test_pads(units: &[Unit]) -> SuppressionPads {
    let specs = || {
        units
            .iter()
            .filter_map(|u| u.morale.as_ref().map(|m| m.spec))
    };
    SuppressionPads {
        shot: specs().map(|s| s.suppression_radius).fold(0.0, f64::max),
        blast: specs()
            .map(|s| consumables::BLAST_RADIUS * s.blast_suppression_radius_factor)
            .fold(0.0, f64::max),
    }
}
