//! A shell concerns only the soldiers whose route, sight or footing its ground can change (#79).

use super::*;
use crate::{
    artillery::{deform, Strike},
    definitions::default_unit_spec,
    navigation::{Route, RouteRequest, SearchScratch},
    perception::{observe_all_with_grid, SightMarks, Sighting},
    spatial::SpatialGrid,
    terrain::TerrainCache,
    test_builders::{hold_soldier, scenario, soldier},
    types::*,
    world::WorldView,
    Battle,
};

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// An 80 by 40 m field with one timber house: its west wall is column 30, its east wall 36.
fn field() -> ArenaMap {
    let mut map = ArenaMap::flat(80, 40);
    map.battlefield = Some(Battlefield {
        rooms: vec![Room {
            x: 30,
            y: 10,
            material: Material::Timber,
            ..Default::default()
        }],
        batteries: vec![],
    });
    map
}

/// The ground that one high-explosive shell at each point changes, with the damage done to `map`.
fn shell(map: &mut ArenaMap, at: &[Point]) -> Vec<ChangedGround> {
    let shots: Vec<Strike> = at
        .iter()
        .map(|&at| Strike {
            at,
            burst: at,
            faction: 0,
            shell: Shell::He,
            shooter: None,
        })
        .collect();
    let mut changed = vec![];
    deform(map, &mut TerrainDelta::default(), &shots, &mut changed);
    changed
}

fn route(
    map: &ArenaMap,
    from: Point,
    goal: Point,
    threats: &[Point],
    preference: RoutePreference,
) -> Route {
    let mut route = Route::default();
    route.prepare(map, from, goal, threats, preference, false);
    route
}

/// Whether `route` for a man at `from` is stale after `ground` changed.
fn stale(mut route: Route, from: Point, ground: &[ChangedGround]) -> bool {
    for g in ground {
        route.note_changed(from, g);
    }
    route.is_stale()
}

#[test]
fn a_line_crosses_the_ground_it_touches() {
    let g = ChangedGround::cell(10, 10, false);
    assert!(g.crosses(point(0., 10.5), point(20., 10.5)));
    assert!(g.crosses(point(10.5, 0.), point(10.5, 20.)));
    assert!(g.crosses(point(0., 0.), point(20., 20.)));
    assert!(g.crosses(point(10.5, 10.5), point(10.5, 10.5)), "inside");
    assert!(!g.crosses(point(0., 10.5), point(8., 10.5)), "stops short");
    assert!(!g.crosses(point(0., 13.), point(20., 13.)));
    assert!(!g.crosses(point(0., 20.), point(20., 10.)), "passes by");
    let joined = g.join(ChangedGround::cell(14, 10, true));
    assert!(joined.opened && joined.crosses(point(13., 0.), point(13., 20.)));
}

#[test]
fn a_shell_reports_the_ground_it_changed() {
    let mut map = field();
    assert_eq!(
        shell(&mut map, &[point(60.5, 30.5)]),
        [ChangedGround::cell(60, 30, false)],
        "a crater in the open"
    );
    map.surfaces[27 * 80 + 60] = Surface::Brush;
    let cleared = shell(&mut map, &[point(60.5, 30.5)]);
    assert!(cleared[0].crosses(point(60.5, 26.5), point(60.5, 26.5)));
    assert!(!cleared[0].opened);
    let breached = shell(&mut map, &[point(30.5, 14.5)]);
    assert!(breached[0].opened, "a timber wall falls at once");
}

#[test]
fn only_a_route_over_the_changed_ground_goes_stale() {
    let mut map = field();
    let (from, goal) = (point(5.5, 30.5), point(75.5, 30.5));
    let across = route(&map, from, goal, &[], RoutePreference::Fastest);
    let ground = shell(&mut map, &[point(40.5, 30.5)]);
    assert!(stale(across.clone(), from, &ground));
    assert!(
        !stale(across.clone(), point(60.5, 30.5), &ground),
        "the ground he already passed no longer matters"
    );
    let away = shell(&mut map, &[point(40.5, 5.5)]);
    assert!(!stale(across, from, &away));
}

#[test]
fn a_fallen_wall_opens_a_shorter_way_on_the_staggered_replan_tick() {
    let mut map = field();
    let (from, goal) = (point(20.5, 14.5), point(50.5, 14.5));
    let mut way = route(&map, from, goal, &[], RoutePreference::Fastest);
    let detour = way.length_for_test(from);
    let ground = shell(&mut map, &[point(30.5, 14.5), point(36.5, 14.5)]);
    way.note_changed(from, &ground[0]);
    assert!(way.is_stale(), "the way round the house passes close to it");

    let cache = TerrainCache::new(&map);
    let mut scratch = SearchScratch::new(cache.width, cache.height);
    let mut prepare = |way: &mut Route, allow_threat_replan| {
        way.prepare_with(
            cache.view(&map),
            &mut scratch,
            RouteRequest {
                from,
                goal,
                unit_def: default_unit_spec(),
                threats: &[],
                preference: RoutePreference::Fastest,
                revealed: false,
                allow_threat_replan,
            },
        );
    };
    prepare(&mut way, false);
    assert!(
        way.is_stale() && way.length_for_test(from) == detour,
        "he follows the old way until his replan tick"
    );
    prepare(&mut way, true);
    assert!(!way.is_stale());
    assert!(
        way.length_for_test(from) < detour - 1.0,
        "{} m through the house, {detour} m round it",
        way.length_for_test(from)
    );
}

#[test]
fn a_route_past_a_house_goes_stale_when_a_wall_falls_there() {
    let (from, goal) = (point(5.5, 21.5), point(75.5, 21.5));
    let mut map = field();
    let past = route(&map, from, goal, &[], RoutePreference::Fastest);
    // The same spot, 7 m from the way: a crater in the open, then a wall that falls.
    let crater = shell(&mut ArenaMap::flat(80, 40), &[point(30.5, 13.5)]);
    assert!(!stale(past.clone(), from, &crater));
    let breach = shell(&mut map, &[point(30.5, 13.5)]);
    assert!(breach[0].opened && !breach[0].crosses(from, goal));
    assert!(stale(past, from, &breach));
}

#[test]
fn a_goal_out_of_reach_is_tried_again_only_when_a_wall_falls() {
    let mut map = field();
    let (from, goal) = (point(5.5, 5.5), point(33.5, 13.5));
    // Block both doors, so nobody can enter.
    for y in [10, 16] {
        map.obstacles.push(Obstacle {
            x: 33,
            y,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
    }
    let shut = route(&map, from, goal, &[], RoutePreference::Fastest);
    assert_eq!(shut.length_for_test(from), 0.0, "no way in");
    let crater = shell(&mut map, &[point(60.5, 30.5)]);
    assert!(!stale(shut.clone(), from, &crater));
    let breach = shell(&mut map, &[point(30.5, 14.5)]);
    assert!(stale(shut, from, &breach));
}

#[test]
fn a_protected_route_goes_stale_when_its_sight_lines_change() {
    let mut map = field();
    let (from, goal) = (point(5.5, 35.5), point(75.5, 35.5));
    let enemy = [point(40.5, 5.5)];
    let ground = shell(&mut map, &[point(42.5, 22.5)]);
    let protected = route(&map, from, goal, &enemy, RoutePreference::Protected);
    assert!(stale(protected, from, &ground));
    let fastest = route(&map, from, goal, &enemy, RoutePreference::Fastest);
    assert!(
        !stale(fastest, from, &ground),
        "a fastest route ignores what the enemy can see"
    );
}

#[test]
fn a_routing_soldier_asks_again_only_when_his_route_changed() {
    let mut map = ArenaMap::flat(80, 40);
    let (from, goal) = (point(5.5, 30.5), point(75.5, 30.5));
    let mut unit = Unit::new(soldier(1, 0, "fr-infantry-1914", from));
    unit.combat.behavior = Behavior::Routing;
    unit.nav.goal = Some(goal);
    unit.nav.route = route(&map, from, goal, &[], RoutePreference::Fastest);
    unit.morale.as_mut().unwrap().routing_planned_tick = Some(1);
    let mut units = [unit];
    wake(&mut units, &shell(&mut map, &[point(40.5, 5.5)]));
    assert!(crate::morale::keeps_routing_route(&units[0], 2));
    wake(&mut units, &shell(&mut map, &[point(40.5, 30.5)]));
    assert!(!crate::morale::keeps_routing_route(&units[0], 2));
}

#[test]
fn only_a_man_whose_spot_or_goal_changed_decides_at_once() {
    let mut map = ArenaMap::flat(80, 40);
    let at = |id, x, y| {
        let mut u = Unit::new(soldier(id, 0, "infantry", point(x, y)));
        u.needs_decision = false;
        u
    };
    let mut units = [
        at(1, 40.5, 20.5),
        at(2, 5.5, 5.5),
        at(3, 5.5, 35.5),
        at(4, 40.5, 24.5),
    ];
    units[1].nav.goal = Some(point(41.5, 20.5));
    units[2].nav.goal = Some(point(75.5, 35.5));
    wake(&mut units, &shell(&mut map, &[point(40.5, 20.5)]));
    assert_eq!(
        units.map(|u| u.needs_decision),
        [true, true, false, false],
        "hit spot, hit goal, elsewhere, four metres off"
    );
}

/// A sees B 200 m away behind a wall that is down now, and C as far away on another line. Both
/// were hidden at A's last sample; between samples he looks again only across `changed`.
#[test]
fn far_sight_between_samples_is_fresh_only_across_the_changed_ground() {
    let map = ArenaMap::flat(260, 80);
    let units: Vec<Unit> = [(1, 0, 10.5, 10.5), (2, 1, 210.5, 10.5), (3, 1, 200.5, 70.5)]
        .map(|(id, side, x, y)| Unit::new(soldier(id, side, "de-infantry-1914", point(x, y))))
        .into();
    let cache = TerrainCache::new(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let look = |ground: &[ChangedGround], previous: &[Sighting], sample| {
        let mut marks = SightMarks::identified_for_test(&units, 5);
        marks.changed().extend_from_slice(ground);
        let mut seen = vec![];
        let world = WorldView {
            units: &units,
            spatial: &spatial,
            terrain: cache.view(&map),
            tick: 5,
        };
        observe_all_with_grid(world, 0, previous, sample, &mut marks, &mut seen);
        seen
    };
    let ids = |seen: &[Sighting]| {
        let mut ids: Vec<_> = seen.iter().map(|s| s.index).collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(ids(&look(&[], &[], true)), [1, 2], "a sample sees both");
    assert!(look(&[], &[], false).is_empty(), "he holds what he had");
    let fallen = [ChangedGround::cell(150, 10, true)];
    assert_eq!(ids(&look(&fallen, &[], false)), [1]);
}

/// Eight shells far from a marching man leave his route and his decision times alone; the same
/// shells on his way have him plan again.
#[test]
fn shells_elsewhere_leave_a_marching_man_alone() {
    let play = |target: Point| {
        let mut map = ArenaMap::flat(80, 40);
        map.patrol = vec![point(5.5, 30.5), point(75.5, 30.5)];
        // The enemy waits out of sight, so nothing but a shell can change the march.
        map.obstacles.push(Obstacle {
            x: 50,
            y: 8,
            width: 30,
            height: 1,
            height_metres: 2.4,
        });
        map.battlefield = Some(Battlefield {
            rooms: vec![],
            batteries: vec![Battery {
                faction: 0,
                gun: "canon-75".into(),
                rounds: 8,
                start_seconds: 1,
                interval_seconds: 2,
                target,
                lift_for_friendlies: false,
                requested: true,
                ..Default::default()
            }],
        });
        let mut b = Battle::new(scenario(
            map,
            vec![
                soldier(1, 0, "infantry", point(5.5, 30.5)),
                hold_soldier(2, 1, "infantry", point(75.5, 2.5), None),
            ],
        ))
        .unwrap();
        let (mut landed, mut marching, mut stale, mut woken) = (0, 0, 0, 0);
        for _ in 0..340 {
            b.step();
            let revision = b.viewer_frame(&Viewer::AllSeeing).terrain_delta().revision;
            if revision > landed {
                landed = revision;
                let u = &b.units_for_test()[0];
                marching += u32::from(u.nav.goal.is_some());
                stale += u32::from(u.nav.route.is_stale());
                woken += u32::from(u.needs_decision);
            }
        }
        assert!(marching >= 4, "shells land while he marches: {marching}");
        (stale, woken)
    };
    assert_eq!(play(point(40.5, 5.5)), (0, 0));
    assert!(play(point(60.5, 30.5)).0 > 0);
}
