//! Tests for `perception`: the incremental post-movement refresh matches a full observation,
//! and distance-tiered sight holds far pairs at their last sample while near pairs stay fresh.

use super::*;
use crate::{definitions::catalog, spatial::SpatialGrid, terrain::TerrainCache, types::*};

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
            WorldView {
                units: &units,
                spatial: &spatial,
                terrain,
                tick,
            },
            i,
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
        WorldView {
            units: &units,
            spatial: &spatial,
            terrain,
            tick,
        },
        &pre,
        &moved,
        &mut marks,
        &mut post,
    );

    for (i, got) in post.iter().enumerate() {
        let mut expected = Vec::new();
        observe_all_with_grid(
            WorldView {
                units: &units,
                spatial: &spatial,
                terrain,
                tick,
            },
            i,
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
fn tiered(map: &ArenaMap, units: &[Unit], previous: &[Sighting], sample: bool) -> Vec<Sighting> {
    let cache = TerrainCache::without_neighbors(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut out = Vec::new();
    let mut marks = SightMarks::identified_for_test(units, 5);
    observe_all_with_grid(
        WorldView {
            units,
            spatial: &spatial,
            terrain: cache.view(map),
            tick: 5,
        },
        0,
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
            body: units[1].body(),
            observed_tick: 1,
            fresh: true,
            range_error: 0.0,
            in_view_since: 0,
        },
        Sighting {
            index: 2,
            position: units[2].nav.position,
            body: units[2].body(),
            observed_tick: 1,
            fresh: true,
            range_error: 0.0,
            in_view_since: 0,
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

#[test]
fn a_man_getting_up_from_cover_looks_afresh_at_once() {
    let map = ArenaMap::flat(260, 20);
    let mut units = [soldier_1914(1, 0, 10.5), soldier_1914(2, 1, 210.5)];
    let cache = TerrainCache::without_neighbors(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    let mut marks = SightMarks::identified_for_test(&units, 0);
    let mut seen = Vec::new();
    // Never on his sample tick: only getting up can make him look.
    let mut look = |units: &[Unit], tick: u32, sample: bool| {
        spatial.rebuild(units);
        let world = WorldView {
            units,
            spatial: &spatial,
            terrain: cache.view(&map),
            tick,
        };
        let previous = std::mem::take(&mut seen);
        observe_all_with_grid(world, 0, &previous, sample, &mut marks, &mut seen);
        (seen[0].position.x, seen[0].fresh)
    };
    assert_eq!(look(&units, 0, true), (210.5, true));
    units[0].combat.duck.ducked = true;
    units[1].nav.position.x = 212.5;
    assert_eq!(look(&units, 60, true), (210.5, false), "down, not looking");
    units[0].combat.duck.ducked = false;
    assert_eq!(look(&units, 61, false), (212.5, true), "up again");
    units[1].nav.position.x = 213.0;
    assert_eq!(
        look(&units, 62, false),
        (212.5, false),
        "back to his cadence"
    );
}
