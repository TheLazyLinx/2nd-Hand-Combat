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
    definitions::{UnitSpec, TUNING},
    map,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::is_hostile,
    types::Point,
    unit::Unit,
};

#[cfg(test)]
use crate::{terrain::TerrainCache, types::ArenaMap};

/// One enemy sighting held by an observer.
///
/// For near pairs (within `sight_near_radius`), fresh sample ticks, and muzzle-flash reveals,
/// `fresh == true` and `(position, def, observed_tick)` reflect the current tick. For held far
/// pairs between sample ticks, `fresh == false` and `(position, def, observed_tick)` remain
/// frozen at the last confirmed sample so unseen movement behind cover never leaks (H1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sighting {
    pub index: usize,
    pub position: Point,
    pub def: &'static UnitSpec,
    pub observed_tick: u32,
    pub fresh: bool,
}

impl PartialEq for Sighting {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
            && self.position == other.position
            && std::ptr::eq(self.def, other.def)
            && self.observed_tick == other.observed_tick
            && self.fresh == other.fresh
    }
}

/// Reusable membership marks for one observer's previous sight list (no per-tick allocation).
#[derive(Default)]
pub(crate) struct SightMarks {
    stamp: Vec<u32>,
    held: Vec<Option<Sighting>>,
    current: u32,
}

impl SightMarks {
    fn load(&mut self, units: usize, previous: &[Sighting]) {
        if self.stamp.len() < units {
            self.stamp.resize(units, 0);
            self.held.resize(units, None);
        }
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            self.stamp.fill(0);
            self.current = 1;
        }
        for &s in previous {
            self.stamp[s.index] = self.current;
            self.held[s.index] = Some(s);
        }
    }

    #[inline]
    fn get(&self, j: usize) -> Option<Sighting> {
        (self.stamp[j] == self.current)
            .then(|| self.held[j])
            .flatten()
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
fn sort_seen(units: &[Unit], observer_pos: Point, seen: &mut [Sighting]) {
    seen.sort_by(|a, b| {
        observer_pos
            .distance(a.position)
            .total_cmp(&observer_pos.distance(b.position))
            .then(
                units[a.index]
                    .placement
                    .id
                    .cmp(&units[b.index].placement.id),
            )
    });
}

/// Sight of hostile `j` at `target_pos` by observer `me`. `held` is `Some(previous_sighting)`
/// when the pass does not sample far pairs fresh; held far sightings retain their earlier sampled
/// position, posture, and tick instead of disclosing live movement between samples.
#[allow(clippy::too_many_arguments)]
#[inline]
fn sight(
    me: &Unit,
    units: &[Unit],
    terrain: Terrain<'_>,
    j: usize,
    target_pos: Point,
    tick: u32,
    revealed: bool,
    held: Option<Option<Sighting>>,
) -> Option<Sighting> {
    let target = &units[j];
    // Per-target budget: exactly `range` for conspicuity 1.0 (legacy-identical).
    let r = me.def.spotting_range * target.def.conspicuity;
    let dx = target_pos.x - me.nav.position.x;
    let dy = target_pos.y - me.nav.position.y;
    let d2 = dx * dx + dy * dy;
    if d2 > (r + 1e-6) * (r + 1e-6) {
        return None;
    }
    // Surrendered soldiers are no longer threats (ADR 0014); legacy units never surrender.
    if target.is_surrendered() {
        return None;
    }
    let near = TUNING.sight_near_radius;
    if let Some(prev) = held {
        if d2 > near * near {
            if let Some(s) = prev {
                return Some(Sighting {
                    index: j,
                    position: s.position,
                    def: s.def,
                    observed_tick: s.observed_tick,
                    fresh: false,
                });
            }
            if !revealed {
                return None;
            }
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
    .then_some(Sighting {
        index: j,
        position: target_pos,
        def: target.def,
        observed_tick: tick,
        fresh: true,
    })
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
    previous: &[Sighting],
    sample: bool,
    marks: &mut SightMarks,
    out: &mut Vec<Sighting>,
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
        let held = (!sample).then(|| marks.get(j));
        if let Some(s) = sight(
            me,
            units,
            terrain,
            j,
            entry.position,
            tick,
            tick < entry.revealed_until,
            held,
        ) {
            out.push(s);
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
    pre: &[Vec<Sighting>],
    moved: &[bool],
    marks: &mut SightMarks,
    post: &mut [Vec<Sighting>],
) {
    if !moved.iter().any(|&m| m) {
        for (i, (dst, src)) in post.iter_mut().zip(pre).enumerate() {
            dst.clear();
            if !units[i].can_act() {
                continue;
            }
            // Drop any hostile that surrendered or fled during this tick's morale stage.
            dst.extend(src.iter().copied().filter(|s| units[s.index].can_act()));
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
        for &s in &pre[i] {
            if !moved[s.index] && units[s.index].can_act() {
                dst.push(s);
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
            if let Some(s) = sight(
                u,
                units,
                terrain,
                j,
                entry.position,
                tick,
                tick < entry.revealed_until,
                Some(marks.get(j)),
            ) {
                dst.push(s);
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
    out.into_iter().map(|s| s.index).collect()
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
            ..Default::default()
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
            ..Default::default()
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
    fn tiered(
        map: &ArenaMap,
        units: &[Unit],
        previous: &[Sighting],
        sample: bool,
    ) -> Vec<Sighting> {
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
            5,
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
        let sampled_pos = Point { x: 200.5, y: 2.5 };
        let prev = [
            Sighting {
                index: 1,
                position: sampled_pos,
                def: units[1].def,
                observed_tick: 1,
                fresh: true,
            },
            Sighting {
                index: 2,
                position: units[2].nav.position,
                def: units[2].def,
                observed_tick: 1,
                fresh: true,
            },
        ];
        // Off the sample tick the far pair keeps its earlier sampled coordinates/tick (not the live
        // behind-wall position) and marks `fresh = false`; the near pair is freshly rechecked.
        let held = tiered(&map, &units, &prev, false);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].index, 1);
        assert_eq!(held[0].position, sampled_pos);
        assert_eq!(held[0].observed_tick, 1);
        assert!(!held[0].fresh);
        assert!(tiered(&map, &units, &[], false).is_empty());
    }

    #[test]
    fn a_revealed_far_hostile_is_checked_at_once_and_samples_are_staggered() {
        let map = ArenaMap::flat(260, 20);
        let mut units = [soldier_1914(1, 0, 10.5), soldier_1914(2, 1, 210.5)];
        assert!(
            tiered(&map, &units, &[], true)
                .iter()
                .any(|s| s.index == 1 && s.fresh),
            "in plain sight"
        );
        assert!(
            tiered(&map, &units, &[], false).is_empty(),
            "not yet sampled"
        );
        units[1].combat.revealed_until = 100;
        let seen = tiered(&map, &units, &[], false);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].index, 1);
        assert!(seen[0].fresh, "muzzle flash checked fresh");
        let n = TUNING.sight_far_refresh_ticks;
        for tick in 0..2 * n {
            let due = (0..n).filter(|&id| far_sample_due(id, tick)).count();
            assert_eq!(due, 1, "one observer in {n} samples each tick");
        }
    }
}
