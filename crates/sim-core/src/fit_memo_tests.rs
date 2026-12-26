//! Tests for `fit_memo`: a fit is remembered for exactly what it was worked out from. That it
//! equals a fresh fitting is asserted on every use in every test battle (`FitMemo::recall`).

use super::FitKey;
use crate::{
    morale::posture::{fit, fitted_firing_body},
    terrain::TerrainCache,
    test_builders::soldier,
    types::{ArenaMap, Obstacle, Point},
    unit::{Body, Unit},
};

/// A French rifleman behind a wall 1 m high and 1 m in front of him, against a standing German
/// 100 m away.
fn behind_a_wall() -> (ArenaMap, FitKey) {
    let mut map = ArenaMap::flat(140, 20);
    map.obstacles.push(Obstacle {
        x: 21,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 1.0,
    });
    let [french, german] = [("fr-infantry-1914", 20.5), ("de-infantry-1914", 120.5)]
        .map(|(kind, x)| Unit::new(soldier(1, 0, kind, Point { x, y: 10.5 })));
    let key = FitKey {
        at: french.nav.position,
        standing: french.standing_def,
        target: german.nav.position,
        body: Body::upright(german.standing_def),
    };
    (map, key)
}

#[test]
fn a_fit_is_remembered_for_exactly_what_it_was_worked_out_from() {
    let (map, key) = behind_a_wall();
    let cache = TerrainCache::new(&map);
    let terrain = cache.view(&map);
    let ask = |k: FitKey| fitted_firing_body(terrain, k.at, k.standing, k.target, k.body);
    assert!(!cache.fit_memo.remembers(key), "nothing asked yet");
    let first = ask(key);
    assert!(first.is_some_and(|f| f.covered), "he fires over the wall");
    assert!(cache.fit_memo.remembers(key));
    assert_eq!(ask(key), first);

    let prone = Body::upright(key.standing.prone.unwrap().posture);
    let crouched = Body {
        crouch: 0.3,
        ..key.body
    };
    let mut others = [key; 5];
    others[0].at.y += 0.5;
    others[1].target.x -= 1.0;
    others[2].body = prone;
    others[3].body = crouched;
    others[4].standing = key.body.spec;
    for (n, other) in others.into_iter().enumerate() {
        assert!(!cache.fit_memo.remembers(other), "case {n}");
        assert_eq!(ask(other), fit(terrain, other), "case {n}");
        assert!(cache.fit_memo.remembers(other), "case {n}");
    }
}

#[test]
fn ground_changed_under_a_fit_brings_a_new_one() {
    let (mut map, key) = behind_a_wall();
    let mut cache = TerrainCache::new(&map);
    let ask = |cache: &TerrainCache, map: &ArenaMap| {
        fitted_firing_body(cache.view(map), key.at, key.standing, key.target, key.body)
    };
    let behind_wall = ask(&cache, &map);
    map.obstacles.clear();
    cache.refresh(&map, &[]);
    let in_the_open = ask(&cache, &map);
    assert_ne!(behind_wall, in_the_open);
    assert!(in_the_open.is_some_and(|f| !f.covered));
}
