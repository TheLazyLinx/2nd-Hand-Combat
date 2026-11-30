//! Per-unit enemy spotting and incremental post-movement observation refresh via `SpatialGrid`.
//!
//! Distance-tiered sight (ADR 0016 §7 amendment): a hostile within `TUNING.sight_near_radius`
//! is checked every pass. A farther hostile is checked fresh only on the observer's sample tick
//! (every `TUNING.sight_far_refresh_ticks` ticks, staggered by observer ID) in the pre-movement
//! pass. Otherwise it keeps the observer's last result for it: last tick's post-movement list
//! before movement, this tick's pre-movement list after it. A revealed far hostile not currently
//! seen is checked every pass, so muzzle flashes are noticed at once.
//!
//! Invariants:
//! - Results are deterministic and read only the observer's own previous sight, never an
//!   unseen enemy's position; held results are the observer's own earlier sight.
//! - Every pair within `sight_near_radius` (all legacy pairs: legacy spotting range is 14 m)
//!   matches a full pairwise scan exactly, so legacy outcomes stay bit-identical.

use crate::{
    definitions::TUNING, map, spatial::SpatialGrid, terrain::Terrain, types::is_hostile,
    types::Point, unit::Unit,
};

#[cfg(test)]
use crate::{terrain::TerrainCache, types::ArenaMap};

/// Reusable membership marks for one observer's previous sight list (no per-tick allocation).
#[derive(Default)]
pub(crate) struct SightMarks {
    stamp: Vec<u32>,
    current: u32,
}

impl SightMarks {
    fn load(&mut self, units: usize, previous: &[usize]) {
        if self.stamp.len() < units {
            self.stamp.resize(units, 0);
        }
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            self.stamp.fill(0);
            self.current = 1;
        }
        for &j in previous {
            self.stamp[j] = self.current;
        }
    }

    #[inline]
    fn contains(&self, j: usize) -> bool {
        self.stamp[j] == self.current
    }
}

/// Whether the pre-movement pass on `tick` checks far pairs fresh for observer `id`.
/// Uses a multiplier coprime to `sight_far_refresh_ticks` (10) so consecutive unit IDs
/// assigned per faction interleave fairly across the refresh window instead of clustering.
#[inline]
pub(crate) fn far_sample_due(id: u32, tick: u32) -> bool {
    tick.wrapping_add(id.wrapping_mul(7))
        .is_multiple_of(TUNING.sight_far_refresh_ticks)
}

#[inline]
fn sort_seen(units: &[Unit], observer_pos: Point, seen: &mut [usize]) {
    seen.sort_by(|a, b| {
        observer_pos
            .distance(units[*a].nav.position)
            .total_cmp(&observer_pos.distance(units[*b].nav.position))
            .then(units[*a].placement.id.cmp(&units[*b].placement.id))
    });
}

/// Sight of hostile `j` at `target_pos` by observer `me`. `held` is the observer's previous
/// result for this pair when the pass does not sample far pairs.
#[inline]
fn sight(
    me: &Unit,
    units: &[Unit],
    terrain: Terrain<'_>,
    j: usize,
    target_pos: Point,
    revealed: bool,
    held: Option<bool>,
) -> bool {
    let target = &units[j];
    // Per-target budget: exactly `range` for conspicuity 1.0 (legacy-identical).
    let r = me.def.spotting_range * target.def.conspicuity;
    let dx = target_pos.x - me.nav.position.x;
    let dy = target_pos.y - me.nav.position.y;
    let d2 = dx * dx + dy * dy;
    if d2 > (r + 1e-6) * (r + 1e-6) {
        return false;
    }
    // Surrendered soldiers are no longer threats (ADR 0014); legacy units never surrender.
    if target.is_surrendered() {
        return false;
    }
    let near = TUNING.sight_near_radius;
    if let Some(was_seen) = held {
        if d2 > near * near && (was_seen || !revealed) {
            return was_seen;
        }
    }
    map::detectable_t(
        terrain,
        me.nav.position,
        target_pos,
        me.def,
        target.def,
        revealed,
    )
}

/// Full observation pass for one observer. `previous` is the observer's last sight list, held
/// for far pairs unless `sample` is set (fresh checks for every pair).
#[allow(clippy::too_many_arguments)]
pub(crate) fn observe_all_with_grid(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    index: usize,
    tick: u32,
    previous: &[usize],
    sample: bool,
    marks: &mut SightMarks,
    out: &mut Vec<usize>,
) {
    out.clear();
    let me = &units[index];
    if !me.can_act() {
        return;
    }
    if !sample {
        marks.load(units.len(), previous);
    }
    let my_faction = me.placement.faction;
    let query = me.def.spotting_range * crate::definitions::max_conspicuity();
    spatial.query_hostile_radius(me.nav.position, query, my_faction, |entry| {
        if !is_hostile(my_faction, entry.faction) {
            return;
        }
        let j = entry.index();
        let held = (!sample).then(|| marks.contains(j));
        if sight(
            me,
            units,
            terrain,
            j,
            entry.position,
            tick < entry.revealed_until,
            held,
        ) {
            out.push(j);
        }
    });
    sort_seen(units, me.nav.position, out);
}

/// Refreshes observations after movement by reusing pre-movement results for stationary pairs
/// and far pairs, and querying the updated `SpatialGrid` for moved units within spotting range.
#[allow(clippy::too_many_arguments)]
pub(crate) fn refresh_post_movement(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    tick: u32,
    pre: &[Vec<usize>],
    moved: &[bool],
    marks: &mut SightMarks,
    post: &mut [Vec<usize>],
) {
    if !moved.iter().any(|&m| m) {
        for (i, (dst, src)) in post.iter_mut().zip(pre).enumerate() {
            dst.clear();
            if !units[i].can_act() {
                continue;
            }
            // Drop any hostile that surrendered or fled during this tick's morale stage.
            dst.extend(src.iter().copied().filter(|&j| units[j].can_act()));
        }
        return;
    }
    for (i, u) in units.iter().enumerate() {
        if !u.can_act() {
            post[i].clear();
            continue;
        }
        if moved[i] {
            observe_all_with_grid(
                units,
                spatial,
                terrain,
                i,
                tick,
                &pre[i],
                false,
                marks,
                &mut post[i],
            );
            continue;
        }
        let dst = &mut post[i];
        dst.clear();
        for &j in &pre[i] {
            if !moved[j] && units[j].can_act() {
                dst.push(j);
            }
        }
        marks.load(units.len(), &pre[i]);
        let my_faction = u.placement.faction;
        let mut added_moved = false;
        let query = u.def.spotting_range * crate::definitions::max_conspicuity();
        spatial.query_hostile_radius(u.nav.position, query, my_faction, |entry| {
            let j = entry.index();
            if !moved[j] || !is_hostile(my_faction, entry.faction) {
                return;
            }
            if sight(
                u,
                units,
                terrain,
                j,
                entry.position,
                tick < entry.revealed_until,
                Some(marks.contains(j)),
            ) {
                dst.push(j);
                added_moved = true;
            }
        });
        if added_moved {
            sort_seen(units, u.nav.position, dst);
        }
    }
}

#[cfg(test)]
pub(crate) fn observe_all(units: &[Unit], map: &ArenaMap, index: usize, tick: u32) -> Vec<usize> {
    let cache = TerrainCache::without_neighbors(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut out = Vec::new();
    // A sampled pass: every pair is checked fresh (a full pairwise scan).
    observe_all_with_grid(
        units,
        &spatial,
        cache.view(map),
        index,
        tick,
        &[],
        true,
        &mut SightMarks::default(),
        &mut out,
    );
    out
}

#[cfg(test)]
pub(crate) fn observe(units: &[Unit], map: &ArenaMap, index: usize, tick: u32) -> Option<usize> {
    observe_all(units, map, index, tick).first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{definitions::catalog, types::*};

    fn make_unit(id: u32, faction: u32, x: f64, y: f64) -> Unit {
        Unit::new(UnitPlacement {
            id,
            faction,
            definition_id: "infantry".into(),
            position: Point { x, y },
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: None,
        })
    }

    #[test]
    fn incremental_post_movement_refresh_matches_full_observation() {
        let mut map = ArenaMap::flat(18, 10);
        for x in 6..12 {
            for y in 2..6 {
                map.surfaces[y * 18 + x] = Surface::Woodland;
            }
        }
        map.obstacles.push(Obstacle {
            x: 9,
            y: 6,
            width: 1,
            height: 2,
            height_metres: 2.4,
        });
        let cache = TerrainCache::without_neighbors(&map);
        let terrain = cache.view(&map);
        let mut spatial = SpatialGrid::new(map.width, map.height);

        let mut units = vec![
            make_unit(1, 0, 3.5, 4.5),  // stationary observer
            make_unit(2, 0, 4.5, 7.5),  // moving observer
            make_unit(3, 1, 7.5, 4.5),  // stationary enemy (seen by 1 & 2)
            make_unit(4, 1, 11.5, 4.5), // moves out of woodland into sight
            make_unit(5, 1, 11.5, 7.5), // moves behind wall out of sight of 2
        ];
        let tick = 5;
        spatial.rebuild(&units);
        let mut pre = vec![Vec::new(); units.len()];
        for (i, slot) in pre.iter_mut().enumerate() {
            observe_all_with_grid(
                &units,
                &spatial,
                terrain,
                i,
                tick,
                &[],
                true,
                &mut SightMarks::default(),
                slot,
            );
        }

        // Move units 1 (index 1), 3 (index 3), and 4 (index 4); keep indices 0 and 2 stationary.
        units[1].nav.position = Point { x: 5.5, y: 7.5 };
        units[3].nav.position = Point { x: 6.5, y: 4.5 };
        units[4].nav.position = Point { x: 12.5, y: 7.5 };
        let moved = [false, true, false, true, true];
        spatial.rebuild(&units);

        let mut post = vec![Vec::new(); units.len()];
        let mut marks = SightMarks::default();
        refresh_post_movement(
            &units, &spatial, terrain, tick, &pre, &moved, &mut marks, &mut post,
        );

        for (i, got) in post.iter().enumerate() {
            let mut expected = Vec::new();
            observe_all_with_grid(
                &units,
                &spatial,
                terrain,
                i,
                tick,
                &[],
                true,
                &mut SightMarks::default(),
                &mut expected,
            );
            assert_eq!(got, &expected, "mismatch for unit index {i}");
        }
    }

    fn soldier_1914(id: u32, faction: u32, x: f64) -> Unit {
        Unit::new(UnitPlacement {
            id,
            faction,
            definition_id: "de-infantry-1914".into(),
            position: Point { x, y: 10.5 },
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: None,
        })
    }

    fn wall_at(x: u32) -> Obstacle {
        Obstacle {
            x,
            y: 5,
            width: 1,
            height: 10,
            height_metres: 2.4,
        }
    }

    /// Observer index 0 at x 10.5; hostile index 1 at 200 m and index 2 at 30 m.
    fn tiered(map: &ArenaMap, units: &[Unit], previous: &[usize], sample: bool) -> Vec<usize> {
        let cache = TerrainCache::without_neighbors(map);
        let mut spatial = SpatialGrid::new(map.width, map.height);
        spatial.rebuild(units);
        let mut out = Vec::new();
        let mut marks = SightMarks::default();
        observe_all_with_grid(
            units,
            &spatial,
            cache.view(map),
            0,
            1,
            previous,
            sample,
            &mut marks,
            &mut out,
        );
        out
    }

    #[test]
    fn far_pairs_hold_their_last_sample_while_near_pairs_are_always_fresh() {
        // Full-height walls hide both hostiles from the observer.
        let mut map = ArenaMap::flat(260, 20);
        map.obstacles.push(wall_at(205));
        map.obstacles.push(wall_at(35));
        let units = [
            soldier_1914(1, 0, 10.5),
            soldier_1914(2, 1, 210.5),
            soldier_1914(3, 1, 40.5),
        ];
        assert!(
            tiered(&map, &units, &[], true).is_empty(),
            "a sample sees neither"
        );
        // Off the sample tick the far pair keeps the earlier sighting; the near pair is fresh.
        assert_eq!(tiered(&map, &units, &[1, 2], false), vec![1]);
        assert!(tiered(&map, &units, &[], false).is_empty());
    }

    #[test]
    fn a_revealed_far_hostile_is_checked_at_once_and_samples_are_staggered() {
        let map = ArenaMap::flat(260, 20);
        let mut units = [soldier_1914(1, 0, 10.5), soldier_1914(2, 1, 210.5)];
        assert!(
            tiered(&map, &units, &[], true).contains(&1),
            "in plain sight"
        );
        assert!(
            tiered(&map, &units, &[], false).is_empty(),
            "not yet sampled"
        );
        units[1].combat.revealed_until = 100;
        assert_eq!(
            tiered(&map, &units, &[], false),
            vec![1],
            "muzzle flash seen"
        );
        let n = TUNING.sight_far_refresh_ticks;
        for tick in 0..2 * n {
            let due = (0..n).filter(|&id| far_sample_due(id, tick)).count();
            assert_eq!(due, 1, "one observer in {n} samples each tick");
        }
    }
}
