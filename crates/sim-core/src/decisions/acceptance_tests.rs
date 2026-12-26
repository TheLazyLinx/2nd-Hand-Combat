//! Acceptance tests for tactical decisions: reachable firing positions, investigation, fallback,
//! hidden-enemy handling, position preferences, withdrawal, patrol, and short-range caps.

use super::*;
use crate::{definitions::catalog, map};
fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}
fn arena() -> ArenaMap {
    ArenaMap::flat(16, 12)
}
fn unit(at: Point) -> Unit {
    Unit::new(UnitPlacement {
        id: 1,
        faction: 0,
        definition_id: "infantry".into(),
        position: at,
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    })
}
fn choose(unit: &Unit, map: &ArenaMap, enemy: Option<Point>) -> Decision {
    let body = crate::unit::Body::upright(crate::definitions::default_unit_spec());
    decide(
        &DecisionInput {
            unit,
            visible_enemy: enemy.map(|position| ThreatInfo { position, body }),
            allies: &[],
            tick: 1,
            visible_enemy_revealed: false,
            visible_enemy_since: 0,
            formation: None,
            order: None,
            mount: None,
            investigation_search_allowed: true,
        },
        map,
        PatrolDirection::Forward,
    )
}
#[test]
fn blocked_straight_approach_selects_a_reachable_firing_position() {
    let mut map = arena();
    map.obstacles.push(Obstacle {
        x: 6,
        y: 5,
        width: 1,
        height: 1,
        height_metres: 0.9,
    });
    let mut u = unit(p(2.5, 5.5));
    u.doctrine.engagement_distance = 4.0;
    let enemy = p(10.5, 5.5);
    let d = choose(&u, &map, Some(enemy));
    let goal = d.goal.unwrap();
    assert!(!map::blocked(&map, goal));
    assert!(goal.distance(enemy) <= 4.0);
    let mut route = d.route.unwrap();
    let mut pos = u.nav.position;
    for _ in 0..200 {
        pos = route.advance(&map, pos, 0.05);
    }
    assert!(pos.distance(goal) < 0.001);
    assert!(map::shot_fraction(&map, pos, enemy) > 0.0);
}
#[test]
fn investigation_moves_to_an_opening_after_sight_loss() {
    let mut map = arena();
    map.obstacles.push(Obstacle {
        x: 7,
        y: 2,
        width: 1,
        height: 8,
        height_metres: 2.5,
    });
    let mut u = unit(p(5.5, 5.5));
    let enemy = p(9.5, 5.5);
    u.perception.remember_for_test(enemy, 0);
    let d = choose(&u, &map, None);
    let goal = d.goal.unwrap();
    assert_ne!(goal, enemy);
    assert!(map::detectable(&map, goal, enemy, false));
    let mut route = d.route.unwrap();
    let mut pos = u.nav.position;
    for _ in 0..250 {
        pos = route.advance(&map, pos, 0.05);
    }
    assert!(pos.distance(goal) < 0.001);
}
#[test]
fn unreachable_investigation_marks_investigated_and_falls_back_to_patrol() {
    let mut map = arena();
    map.patrol = vec![p(2.5, 2.5)];
    // Full dividing wall across the entire map height isolates the remembered position.
    map.obstacles.push(Obstacle {
        x: 7,
        y: 0,
        width: 1,
        height: 12,
        height_metres: 2.5,
    });
    let mut u = unit(p(5.5, 5.5));
    u.perception.remember_for_test(p(9.5, 5.5), 0);
    let d = choose(&u, &map, None);
    assert!(d.mark_investigated);
    assert_eq!(d.behavior, Behavior::Searching);
    assert_eq!(d.goal, Some(p(2.5, 2.5)));
}
#[test]
fn a_man_who_sees_the_reported_spot_from_where_he_stands_marches_on() {
    // Down behind a low wall he need only rise to see the spot. Sent to look from where he was, he
    // halted, and with a report coming in every second he never marched on.
    let mut map = arena();
    map.patrol = vec![p(2.5, 2.5)];
    map.obstacles.push(Obstacle {
        x: 7,
        y: 3,
        width: 1,
        height: 6,
        height_metres: 1.0,
    });
    let mut u = unit(p(5.5, 5.5));
    u.crouch = 1.0;
    u.perception.remember_for_test(p(9.5, 5.5), 0);
    let d = choose(&u, &map, None);
    assert_eq!(
        (d.behavior, d.goal),
        (Behavior::Searching, Some(p(2.5, 2.5)))
    );
    assert!(
        d.looked && !d.mark_investigated,
        "looked at, not out of reach"
    );
}
#[test]
fn a_refused_wide_investigation_defers_without_marking_the_contact() {
    let mut map = arena();
    map.patrol = vec![p(2.5, 2.5)];
    map.obstacles.push(Obstacle {
        x: 7,
        y: 0,
        width: 1,
        height: 12,
        height_metres: 2.5,
    });
    let mut u = unit(p(5.5, 5.5));
    u.perception.remember_for_test(p(9.5, 5.5), 0);
    let cache = crate::terrain::TerrainCache::new(&map);
    let mut scratch = SearchScratch::new(cache.width, cache.height);
    let mut outcome = |allowed: bool| {
        let input = DecisionInput {
            unit: &u,
            visible_enemy: None,
            allies: &[],
            tick: 1,
            visible_enemy_revealed: false,
            visible_enemy_since: 0,
            formation: None,
            order: None,
            mount: None,
            investigation_search_allowed: allowed,
        };
        decide_with_compliance(
            &input,
            cache.view(&map),
            &mut scratch,
            &mut Vec::new(),
            PatrolDirection::Forward,
        )
    };
    let refused = outcome(false);
    assert_eq!(refused.investigation, InvestigationSearch::Deferred);
    assert!(
        !refused.decision.mark_investigated,
        "deferred, not unreachable"
    );
    assert_eq!(
        refused.decision.goal,
        Some(p(2.5, 2.5)),
        "patrols meanwhile"
    );
    let granted = outcome(true);
    assert_eq!(granted.investigation, InvestigationSearch::Ran);
    assert!(granted.decision.mark_investigated);
}
#[test]
fn fallback_reaches_solid_protection_and_retains_goal() {
    let mut map = arena();
    map.obstacles.push(Obstacle {
        x: 5,
        y: 3,
        width: 1,
        height: 1,
        height_metres: 2.5,
    });
    let enemy = p(12.5, 5.5);
    let mut u = unit(p(8.5, 5.5));
    u.doctrine.fallback_hp = 100.0;
    let d = choose(&u, &map, Some(enemy));
    let goal = d.goal.unwrap();
    assert!(
        map::shot_fraction(&map, enemy, goal) < map::shot_fraction(&map, enemy, u.nav.position)
    );
    let mut route = d.route.unwrap();
    u.nav.fallback_goal = Some(goal);
    u.nav.fallback_threat = Some(enemy);
    for _ in 0..200 {
        u.nav.position = route.advance(&map, u.nav.position, 0.05);
        if u.nav.position.distance(goal) > 0.3 {
            assert_eq!(choose(&u, &map, Some(enemy)).goal, Some(goal));
        }
    }
    assert!(u.nav.position.distance(goal) < 0.001);
}
#[test]
fn hidden_enemy_is_not_used_without_memory() {
    let map = arena();
    let mut u = unit(p(2.5, 2.5));
    u.doctrine.fallback_hp = 100.0;
    let d = choose(&u, &map, None);
    assert_eq!(d.behavior, Behavior::Defending);
    assert!(d.goal.is_none());
}
#[test]
fn position_preferences_choose_distinct_reachable_positions() {
    let mut map = arena();
    map.obstacles.push(Obstacle {
        x: 9,
        y: 4,
        width: 1,
        height: 1,
        height_metres: 0.9,
    });
    for y in 5..8 {
        for x in 5..9 {
            map.surfaces[y * 16 + x] = Surface::Woodland;
        }
    }
    let enemy = p(12.5, 5.5);
    let mut u = unit(p(8.5, 6.5));
    u.doctrine.position_preference = PositionPreference::Cover;
    let cover_decision = choose(&u, &map, Some(enemy));
    let cover = cover_decision.goal.unwrap();
    u.doctrine.position_preference = PositionPreference::Concealment;
    let concealed_decision = choose(&u, &map, Some(enemy));
    let concealed = concealed_decision.goal.unwrap();
    assert_ne!(cover, concealed);
    assert!(map::shot_fraction(&map, enemy, cover) < map::shot_fraction(&map, enemy, concealed));
    assert!(map::spotting_cost(&map, enemy, concealed) > map::spotting_cost(&map, enemy, cover));
    let mut moving = u.clone();
    moving.doctrine.position_preference = PositionPreference::Cover;
    moving.combat.behavior = Behavior::Advancing;
    moving.nav.goal = Some(cover);
    let mut cover_route = cover_decision.route.clone().unwrap();
    for _ in 0..20 {
        moving.nav.position = cover_route.advance(&map, moving.nav.position, 0.05);
        if moving.nav.position.distance(cover) > 0.2 {
            assert_eq!(choose(&moving, &map, Some(enemy)).goal, Some(cover));
        }
    }
    for (goal, mut route) in [
        (cover, cover_decision.route.unwrap()),
        (concealed, concealed_decision.route.unwrap()),
    ] {
        let mut pos = u.nav.position;
        for _ in 0..200 {
            pos = route.advance(&map, pos, 0.05);
        }
        assert!(pos.distance(goal) < 0.001);
    }
}
#[test]
fn empty_ammunition_withdrawal_depends_on_doctrine() {
    let map = arena();
    let mut u = unit(p(5.5, 5.5));
    while u.inventory.consume("rifle-ammo").is_ok() {}
    for w in &mut u.combat.weapons {
        w.loaded = 0;
    }
    let retreat = choose(&u, &map, Some(p(10.5, 5.5)));
    assert_eq!(retreat.behavior, Behavior::FallingBack);
    u.doctrine.out_of_ammo_behavior = OutOfAmmoBehavior::ContinueDoctrine;
    let continued = choose(&u, &map, Some(p(10.5, 5.5)));
    assert_eq!(continued.behavior, Behavior::Engaging);
}
#[test]
fn patrol_follows_faction_patrol_direction() {
    let mut map = arena();
    map.patrol = vec![p(2.5, 2.5), p(6.5, 2.5), p(10.5, 2.5)];
    let mut u = unit(p(6.5, 2.5));
    u.nav.patrol_index = 1;
    let input = DecisionInput {
        unit: &u,
        visible_enemy: None,
        allies: &[],
        tick: 1,
        visible_enemy_revealed: false,
        visible_enemy_since: 0,
        formation: None,
        order: None,
        mount: None,
        investigation_search_allowed: true,
    };
    let forward = decide(&input, &map, PatrolDirection::Forward);
    let reverse = decide(&input, &map, PatrolDirection::Reverse);
    assert_eq!(forward.patrol_index, 2);
    assert_eq!(forward.goal, Some(p(10.5, 2.5)));
    assert_eq!(reverse.patrol_index, 0);
    assert_eq!(reverse.goal, Some(p(2.5, 2.5)));
}
#[test]
fn short_range_weapon_caps_approach_and_reposition_distance() {
    let mut map = arena();
    // Cover at (6, 5) sits 6.5 m from enemy at (12.5, 5.5): inside doctrine 10 m, outside carbine 5 m.
    map.obstacles.push(Obstacle {
        x: 6,
        y: 5,
        width: 1,
        height: 1,
        height_metres: 0.9,
    });
    let mut u = Unit::new(UnitPlacement {
        id: 1,
        faction: 0,
        definition_id: "infantry".into(),
        position: p(8.5, 5.5),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline {
            entries: vec![
                LoadoutEntry {
                    item_id: "test-carbine".into(),
                    quantity: 1,
                },
                LoadoutEntry {
                    item_id: "rifle-ammo".into(),
                    quantity: 30,
                },
            ],
        }),
        ..Default::default()
    });
    u.doctrine.engagement_distance = 10.0;
    u.doctrine.position_preference = PositionPreference::Cover;
    let enemy = p(12.5, 5.5);
    // Unit is 4.0 m from enemy (within carbine range 5.0 m): reposition must not pick cover > 5.0 m away.
    let decision = choose(&u, &map, Some(enemy));
    if let Some(goal) = decision.goal {
        assert!(
            goal.distance(enemy) <= 5.0 + 1e-9,
            "reposition goal must stay within equipped weapon range (5.0 m), got {}",
            goal.distance(enemy)
        );
    }
    // Unit at 7.0 m from enemy (within doctrine 10.0 m, beyond carbine 5.0 m): must advance to <= 5.0 m.
    u.nav.position = p(5.5, 5.5);
    let approach = choose(&u, &map, Some(enemy));
    assert_eq!(approach.behavior, Behavior::Advancing);
    let approach_goal = approach.goal.expect("must approach to weapon range");
    assert!(
        approach_goal.distance(enemy) <= 5.0 + 1e-6,
        "approach goal must close to weapon range (5.0 m), got {}",
        approach_goal.distance(enemy)
    );
}
