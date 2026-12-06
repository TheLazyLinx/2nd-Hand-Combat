//! An order's route preference is the one movement plans with (ADR 0021 §7): an officer told to
//! move by a Protected route walks the covered lane behind a wall, exactly as one whose doctrine
//! is Protected, while the same move on his Fastest doctrine stays on the open line.

use super::*;
use crate::{battle::Battle, definitions::default_factions};

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// The officer's path (one point per tick) on a `CommanderMove` from `(10.5, 30.5)` to
/// `(90.5, 30.5)`, past an unarmed German at `(55.5, 1.5)` in plain view. A 2.4 m wall along
/// `y = 34` (x 20..80) hides a lane just south of the straight line.
fn officer_path(
    doctrine_route: RoutePreference,
    order_route: Option<RoutePreference>,
) -> Vec<Point> {
    let unarmed = |id, faction, def: &str, pos, route| UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: pos,
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            route_preference: route,
            ..Default::default()
        },
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let mut map = ArenaMap::flat(100, 60);
    map.obstacles.push(Obstacle {
        x: 20,
        y: 34,
        width: 60,
        height: 1,
        height_metres: 2.4,
    });
    let mut battle = Battle::new(Scenario {
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![],
        units: vec![
            unarmed(1, 0, "fr-officer-1914", p(10.5, 30.5), Some(doctrine_route)),
            unarmed(20, 1, "de-infantry-1914", p(55.5, 1.5), None),
        ],
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        }),
        time_limit: None,
    })
    .expect("valid scenario");
    // Let the officer spot the German before moving off.
    for _ in 0..20 {
        battle.step();
    }
    assert!(
        battle.units_for_test()[0].perception.primary().is_some(),
        "the officer knows the German"
    );
    battle
        .queue_order(OrderInput {
            target: OrderTarget::CommanderSelf,
            payload: OrderPayload::CommanderMove {
                destination: p(90.5, 30.5),
                route: order_route,
            },
            plan: None,
        })
        .expect("commander move accepted");
    (0..600)
        .map(|_| {
            battle.step();
            battle.units_for_test()[0].nav.position
        })
        .collect()
}

fn deepest_y(path: &[Point]) -> f64 {
    path.iter().map(|q| q.y).fold(f64::MIN, f64::max)
}

#[test]
fn order_route_preference_is_the_route_movement_plans() {
    let ordered = officer_path(RoutePreference::Fastest, Some(RoutePreference::Protected));
    let doctrinal = officer_path(RoutePreference::Protected, None);
    let fastest = officer_path(RoutePreference::Fastest, None);
    assert_eq!(
        ordered, doctrinal,
        "a Protected order walks the doctrine-Protected path"
    );
    assert!(
        deepest_y(&ordered) > 35.0,
        "the protected route uses the lane behind the wall, deepest y {}",
        deepest_y(&ordered)
    );
    assert!(
        deepest_y(&fastest) < 34.0,
        "the fastest route stays on the open line, deepest y {}",
        deepest_y(&fastest)
    );
}
