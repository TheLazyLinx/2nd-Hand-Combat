//! Native tests for pathfinding, the neighbor-time cache, route preferences, and coarse risk.

use super::*;
use crate::{definitions::default_unit_spec, terrain::TerrainCache};

#[cfg(test)]
mod routes {
    use super::*;

    /// Plans a fastest route for `def`, advances along it, then re-prepares with one more threat.
    /// Returns whether the route was replanned (its progress reset).
    fn replans_on_new_threat(def: &'static UnitSpec) -> bool {
        let mut map = ArenaMap::flat(60, 20);
        map.obstacles.push(Obstacle {
            x: 20,
            y: 0,
            width: 1,
            height: 15,
            height_metres: 2.4,
        });
        let cache = TerrainCache::new(&map);
        let terrain = cache.view(&map);
        let mut scratch = SearchScratch::new(cache.width, cache.height);
        let goal = Point { x: 50.5, y: 5.5 };
        let threat = |x: f64| ThreatInfo {
            position: Point { x, y: 18.5 },
            body: crate::unit::Body::upright(def),
        };
        let mut route = Route::default();
        let start = Point { x: 5.5, y: 5.5 };
        let one = [threat(40.5)];
        route.prepare_with(
            terrain,
            &mut scratch,
            RouteRequest {
                from: start,
                goal,
                unit_def: def,
                threats: &one,
                preference: RoutePreference::Fastest,
                revealed: false,
                allow_threat_replan: true,
            },
        );
        let mut pos = start;
        for _ in 0..200 {
            pos = route.advance_t(terrain, pos, 0.05, def.speed);
        }
        assert!(route.next > 0, "the soldier made progress along the route");
        let two = [threat(40.5), threat(45.5)];
        route.prepare_with(
            terrain,
            &mut scratch,
            RouteRequest {
                from: pos,
                goal,
                unit_def: def,
                threats: &two,
                preference: RoutePreference::Fastest,
                revealed: false,
                allow_threat_replan: true,
            },
        );
        route.next == 0
    }

    #[test]
    fn a_new_threat_replans_legacy_fastest_routes_but_not_1914_ones() {
        let legacy = crate::definitions::unit_spec("test-dummy").unwrap();
        assert!(replans_on_new_threat(legacy));
        assert!(!replans_on_new_threat(default_unit_spec()));
        let french = crate::definitions::unit_spec("fr-infantry-1914").unwrap();
        assert!(!replans_on_new_threat(french));
    }
    fn arena() -> ArenaMap {
        ArenaMap {
            battlefield: None,
            width: 7,
            height: 5,
            surfaces: vec![Surface::Open; 35],
            elevations: vec![0.0; 48],
            obstacles: vec![],
            patrol: vec![],
        }
    }
    #[test]
    fn routes_around_wall_and_reaches_goal() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 4,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        let mut route = Search::new(&map, start, None, RoutePreference::Fastest).route(
            &map,
            goal,
            None,
            RoutePreference::Fastest,
        );
        let mut p = start;
        for _ in 0..300 {
            let next = route.advance(&map, p, 0.05);
            assert!(map::travel_time(&map, p, next).is_some());
            p = next;
        }
        assert!(p.distance(goal) < 1e-6);
    }
    #[test]
    fn targeted_search_matches_full_weighted_routes_through_detours() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 4,
            height_metres: 2.5,
        });
        map.surfaces[4 * 7 + 3] = Surface::Mud;
        let start = Point { x: 1.5, y: 1.5 };
        let targets = [Point { x: 5.5, y: 1.5 }, Point { x: 5.5, y: 3.5 }];
        let threats = [Point { x: 6.5, y: 0.5 }];
        for preference in [RoutePreference::Fastest, RoutePreference::Protected] {
            let full = Search::with_threats(&map, start, &threats, preference, false);
            let limited = Search::for_targets(&map, start, &threats, preference, false, &targets);
            for target in targets {
                assert_eq!(full.cost(target), limited.cost(target));
                assert_eq!(full.path(&map, target), limited.path(&map, target));
            }
        }
    }
    #[test]
    fn nearby_target_does_not_expand_the_whole_large_map() {
        let map = ArenaMap::flat(128, 128);
        let start = Point { x: 57.5, y: 55.5 };
        let goal = Point { x: 61.5, y: 55.5 };
        let search =
            Search::for_targets(&map, start, &[], RoutePreference::Fastest, false, &[goal]);
        assert!(search.cost(goal).is_some());
        assert!(search.costs.iter().filter(|cost| cost.is_finite()).count() < 200);
    }
    #[test]
    fn targeted_search_explores_all_reachable_cells_for_unreachable_target() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 5,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let targets = [Point { x: 2.5, y: 1.5 }, Point { x: 5.5, y: 1.5 }];
        let full = Search::with_threats(&map, start, &[], RoutePreference::Fastest, false);
        let limited =
            Search::for_targets(&map, start, &[], RoutePreference::Fastest, false, &targets);
        for target in targets {
            assert_eq!(full.cost(target), limited.cost(target));
        }
    }
    #[test]
    fn weighted_search_prefers_faster_surface() {
        let mut map = arena();
        for x in 1..6 {
            map.surfaces[2 * 7 + x] = Surface::Mud;
        }
        let start = Point { x: 0.5, y: 2.5 };
        let goal = Point { x: 6.5, y: 2.5 };
        let search = Search::new(&map, start, None, RoutePreference::Fastest);
        assert!(search.cost(goal).unwrap() < map::travel_time(&map, start, goal).unwrap());
    }
    #[test]
    fn unreachable_goal_has_no_route() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 3,
            y: 0,
            width: 1,
            height: 5,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        assert!(Search::new(&map, start, None, RoutePreference::Fastest)
            .cost(goal)
            .is_none());
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    #[test]
    fn small_threat_movement_keeps_route_progress() {
        let map = ArenaMap {
            battlefield: None,
            width: 7,
            height: 5,
            surfaces: vec![Surface::Open; 35],
            elevations: vec![0.0; 48],
            obstacles: vec![Obstacle {
                x: 3,
                y: 0,
                width: 1,
                height: 4,
                height_metres: 2.5,
            }],
            patrol: vec![],
        };
        let start = Point { x: 1.5, y: 1.5 };
        let goal = Point { x: 5.5, y: 1.5 };
        let mut route = Route::default();
        route.prepare(
            &map,
            start,
            goal,
            &[Point { x: 6.5, y: 1.5 }],
            RoutePreference::Protected,
            false,
        );
        let p = route.advance(&map, start, 0.8);
        let remaining = route.path[route.next..].to_vec();
        route.prepare(
            &map,
            p,
            goal,
            &[Point { x: 6.4, y: 1.5 }],
            RoutePreference::Protected,
            false,
        );
        assert_eq!(&route.path[route.next..], remaining.as_slice());
        assert!(route.advance(&map, p, 0.1).distance(p) > 0.0);
    }
}

#[cfg(test)]
mod preference_tests {
    use super::*;
    #[test]
    fn firing_reveal_increases_route_risk_through_vegetation() {
        let mut map = ArenaMap::flat(120, 4);
        map.surfaces.fill(Surface::Woodland);
        let enemy = Point { x: 1.5, y: 1.5 };
        // 104 m through Woodland (x3 = 312 > 300 m spotting) conceals until revealed.
        let start = Point { x: 105.5, y: 1.5 };
        let end = Point { x: 106.5, y: 1.5 };
        let time = map::travel_time(&map, start, end).unwrap();
        let concealed = weighted(
            &map,
            start,
            end,
            time,
            &[enemy],
            RoutePreference::Protected,
            false,
        );
        let revealed = weighted(
            &map,
            start,
            end,
            time,
            &[enemy],
            RoutePreference::Protected,
            true,
        );
        assert_eq!(concealed, time);
        assert!(revealed > concealed);
    }
    #[test]
    fn second_known_threat_changes_protected_route() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let north = Point { x: 7.5, y: 0.5 };
        let south = Point { x: 7.5, y: 9.5 };
        let mut one =
            Search::with_threats(&map, start, &[north], RoutePreference::Protected, false)
                .route_with_threats(&map, goal, &[north], RoutePreference::Protected);
        let mut both = Search::with_threats(
            &map,
            start,
            &[north, south],
            RoutePreference::Protected,
            false,
        )
        .route_with_threats(&map, goal, &[north, south], RoutePreference::Protected);
        let one_pos = one.advance(&map, start, 1.5);
        let both_pos = both.advance(&map, start, 1.5);
        assert!(
            one_pos.distance(both_pos) > 0.5,
            "one={one_pos:?} both={both_pos:?}"
        );
    }
    #[test]
    fn protected_route_uses_less_exposed_path() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let enemy = Point { x: 7.5, y: 0.5 };
        let mut fast = Search::new(&map, start, Some(enemy), RoutePreference::Fastest).route(
            &map,
            goal,
            Some(enemy),
            RoutePreference::Fastest,
        );
        let mut safe = Search::new(&map, start, Some(enemy), RoutePreference::Protected).route(
            &map,
            goal,
            Some(enemy),
            RoutePreference::Protected,
        );
        let measure = |route: &mut Route| {
            let mut p = start;
            let mut exposure = 0.0;
            let mut steps = 0;
            while p.distance(goal) > 0.001 && steps < 400 {
                p = route.advance(&map, p, 0.05);
                if map::detectable(&map, enemy, p, false) {
                    exposure += 0.05 * map::shot_fraction(&map, enemy, p);
                }
                steps += 1;
            }
            assert!(p.distance(goal) < 0.001);
            (steps, exposure)
        };
        let (fast_steps, fast_exposure) = measure(&mut fast);
        let (safe_steps, safe_exposure) = measure(&mut safe);
        assert!(safe_steps > fast_steps);
        assert!(safe_exposure < fast_exposure);
    }
}

#[cfg(test)]
mod coarse_risk_tests {
    use super::*;

    /// Coarse risk (cell centres only, option L) still steers a protected route behind cover.
    #[test]
    fn coarse_protected_search_still_routes_behind_cover() {
        let mut map = ArenaMap::flat(16, 12);
        map.obstacles.push(Obstacle {
            x: 3,
            y: 4,
            width: 10,
            height: 1,
            height_metres: 2.5,
        });
        let cache = TerrainCache::new(&map);
        let terrain = cache.view(&map);
        let def = default_unit_spec();
        let start = Point { x: 1.5, y: 3.5 };
        let goal = Point { x: 14.5, y: 3.5 };
        let enemy = Point { x: 7.5, y: 0.5 };
        let threats = [ThreatInfo {
            position: enemy,
            body: crate::unit::Body::upright(def),
        }];
        let exposure_along = |preference: RoutePreference, coarse_risk: bool| {
            let mut scratch = SearchScratch::new(cache.width, cache.height);
            let params = SearchParams {
                start,
                unit_def: def,
                threats: &threats,
                preference,
                revealed: false,
                coarse_risk,
            };
            scratch.run_astar(terrain, &params, goal);
            let mut route = scratch.route_with_threats(terrain, goal, &threats, preference);
            let (mut p, mut exposure) = (start, 0.0);
            for _ in 0..400 {
                p = route.advance(&map, p, 0.05);
                if map::detectable(&map, enemy, p, false) {
                    exposure += 0.05 * map::shot_fraction(&map, enemy, p);
                }
            }
            assert!(p.distance(goal) < 0.001, "reaches the goal");
            exposure
        };
        let fastest = exposure_along(RoutePreference::Fastest, false);
        let fine = exposure_along(RoutePreference::Protected, false);
        let coarse = exposure_along(RoutePreference::Protected, true);
        assert!(fine < fastest, "fine {fine} vs fastest {fastest}");
        assert!(coarse < fastest, "coarse {coarse} vs fastest {fastest}");
    }
}
