//! Tests for `sight_memo`: an answer lasts exactly as long as both men stay as they were and the
//! ground is unchanged, and is used only inside a pass. That it equals a fresh check is asserted
//! on every use in every test battle (`SightMemo::detects`).

use crate::{
    terrain::TerrainCache,
    test_builders::soldier,
    types::{ArenaMap, Point},
    unit::Unit,
};

fn squad() -> Vec<Unit> {
    [(1, 0, 10.5), (2, 1, 40.5), (3, 1, 60.5)]
        .map(|(id, side, x)| {
            let at = Point { x, y: 10.5 };
            Unit::new(soldier(id, side, "de-infantry-1914", at))
        })
        .into()
}

#[test]
fn an_answer_lasts_until_either_man_changes() {
    type Change = fn(&mut Unit);
    let changes: [(&str, Change); 4] = [
        ("moved", |u| u.nav.position.x += 0.01),
        ("got down", |u| u.def = u.def.prone.unwrap().posture),
        ("crouched", |u| u.crouch = 0.2),
        ("raised his binoculars", |u| {
            u.perception.optics_range = 900.0
        }),
    ];
    for (name, change) in changes {
        for changed in [0, 1] {
            let map = ArenaMap::flat(80, 20);
            let memo = TerrainCache::new(&map).sight_memo;
            let mut units = squad();
            memo.begin_pass(&units);
            assert!(memo.detects(0, 1, false, || true));
            assert!(!memo.detects(0, 2, false, || false));
            memo.end_pass();

            memo.begin_pass(&units);
            memo.end_pass();
            assert!(memo.remembers(0, 1), "nobody changed");

            change(&mut units[changed]);
            memo.begin_pass(&units);
            assert!(!memo.remembers(0, 1), "man {changed} {name}");
            assert_eq!(memo.remembers(0, 2), changed == 1, "man {changed} {name}");
            // The new answer replaces the old one.
            assert!(!memo.detects(0, 1, false, || false), "{name}");
            assert!(memo.remembers(0, 1));
            memo.end_pass();
        }
    }
}

#[test]
fn a_shot_that_reveals_a_man_has_its_own_answer() {
    let memo = TerrainCache::new(&ArenaMap::flat(80, 20)).sight_memo;
    memo.begin_pass(&squad());
    assert!(!memo.detects(0, 1, false, || false));
    assert!(memo.detects(0, 1, true, || true));
    assert!(!memo.detects(0, 1, false, || false));
    memo.end_pass();
}

#[test]
fn outside_a_pass_every_check_is_fresh() {
    let memo = TerrainCache::new(&ArenaMap::flat(80, 20)).sight_memo;
    assert!(memo.detects(0, 1, false, || true), "before any pass");
    memo.begin_pass(&squad());
    assert!(memo.detects(0, 1, false, || true));
    memo.end_pass();
    assert!(!memo.detects(0, 1, false, || false));
}

#[test]
fn a_shell_that_changes_the_ground_clears_the_memory() {
    let map = ArenaMap::flat(80, 20);
    let mut cache = TerrainCache::new(&map);
    let units = squad();
    cache.sight_memo.begin_pass(&units);
    assert!(cache.sight_memo.detects(0, 1, false, || true));
    cache.sight_memo.end_pass();
    // What a battle does once a shell has changed the map.
    cache.refresh(&map, &[]);
    cache.sight_memo.begin_pass(&units);
    assert!(!cache.sight_memo.detects(0, 1, false, || false));
    cache.sight_memo.end_pass();
}
