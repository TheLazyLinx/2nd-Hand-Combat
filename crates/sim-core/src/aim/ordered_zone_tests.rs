//! Fire on an ordered zone and enemies who threaten the shooter (ADR 0019, amendment of
//! 22 December 2026): he answers them and nobody else, and a new manoeuvre ends the order.

use crate::{
    default_factions,
    test_builders::{hold_soldier, scenario as base_scenario},
    types::*,
    Battle,
};

const RIFLEMAN: u32 = 1;
const ENEMY: u32 = 2;
const ZONE: Point = Point { x: 100.5, y: 70.5 };

/// A French rifleman ordered to fire on a zone off to one side, and a German at `enemy_at`: a
/// rifleman who fires on him, or an officer whose pistol cannot reach.
fn battle(enemy_def: &str, enemy_at: Point, then: Option<OrderPayload>) -> Battle {
    let zone = OrderPayload::FireOnBeatenZone {
        center: ZONE,
        radius: 5.0,
    };
    let steps = [Some(zone), then]
        .into_iter()
        .flatten()
        .map(|payload| OrderStep {
            payload,
            advance_when: StepCompletion::AfterSeconds { seconds: 5.0 },
        })
        .collect();
    let mut factions = default_factions();
    for f in &mut factions {
        f.doctrine.fallback_hp = Some(0.0);
    }
    let mut b = Battle::new(Scenario {
        seed: 5,
        factions,
        groups: vec![GroupDefinition {
            id: 10,
            name: "Fire base".into(),
            faction: 0,
            parent: None,
            leader: Some(RIFLEMAN),
            doctrine: DoctrineOverrides::default(),
            standing_plan: Some(OrderPlan {
                steps,
                contingencies: vec![],
            }),
        }],
        ..base_scenario(
            ArenaMap::flat(200, 100),
            vec![
                hold_soldier(
                    RIFLEMAN,
                    0,
                    "fr-infantry-1914",
                    Point { x: 20.5, y: 20.5 },
                    Some(10),
                ),
                hold_soldier(ENEMY, 1, enemy_def, enemy_at, None),
            ],
        )
    })
    .unwrap();
    b.identify_all_for_test();
    b
}

/// Steps for `seconds`, keeping both men unhurt and calm; whether the rifleman ever fired at the
/// enemy, and how many shots he fired in all.
fn fires_at_enemy(b: &mut Battle, seconds: u32) -> (bool, u32) {
    let mut at_enemy = false;
    for _ in 0..seconds * 20 {
        for id in [RIFLEMAN, ENEMY] {
            b.bench_keep_unhurt(id, true);
        }
        b.step();
        let u = &b.units_for_test()[0];
        at_enemy |= u.combat.fire_target.is_some_and(|(id, _)| id == ENEMY);
    }
    (at_enemy, b.units_for_test()[0].combat.shots)
}

const FAR: Point = Point { x: 120.5, y: 20.5 };
const NEAR: Point = Point { x: 40.5, y: 20.5 };

#[test]
fn a_man_firing_on_a_zone_answers_an_enemy_who_fires_on_him() {
    let (at_enemy, _) = fires_at_enemy(&mut battle("de-infantry-1914", FAR, None), 40);
    assert!(at_enemy);
}

#[test]
fn a_man_firing_on_a_zone_answers_an_enemy_close_by() {
    let (at_enemy, _) = fires_at_enemy(&mut battle("de-officer-1914", NEAR, None), 20);
    assert!(at_enemy);
}

#[test]
fn a_man_firing_on_a_zone_leaves_a_harmless_enemy_alone() {
    let (at_enemy, shots) = fires_at_enemy(&mut battle("de-officer-1914", FAR, None), 40);
    assert!(!at_enemy);
    assert!(shots > 2, "he keeps firing on the zone: {shots}");
}

#[test]
fn every_manoeuvre_order_ends_the_fire_on_a_zone() {
    let here = Point { x: 20.5, y: 20.5 };
    for order in [
        OrderPayload::MoveAdvance {
            destination: here,
            route: None,
        },
        OrderPayload::Hold { position: None },
        OrderPayload::Hold {
            position: Some(here),
        },
        OrderPayload::AssaultCharge { target_point: here },
        OrderPayload::FallBackRally { destination: here },
    ] {
        let mut b = battle("de-officer-1914", FAR, Some(order));
        for _ in 0..60 {
            b.step();
        }
        assert!(b.units_for_test()[0].combat.beaten_zone_order.is_some());
        for _ in 0..60 {
            b.step();
        }
        assert_eq!(
            b.units_for_test()[0].combat.beaten_zone_order,
            None,
            "{order:?}"
        );
        let (at_enemy, _) = fires_at_enemy(&mut b, 20);
        assert!(
            at_enemy,
            "he is free to fire at whom he sees after {order:?}"
        );
    }
}

/// A bank `height` metres high, 8 m in front of a rifleman whose muzzle is 1.4 m up.
#[test]
fn he_does_not_fire_at_a_zone_through_the_bank_in_front_of_him() {
    for (height, fires) in [(1.0, true), (2.4, false)] {
        let mut map = ArenaMap::flat(100, 20);
        map.obstacles = vec![Obstacle {
            x: 18,
            y: 0,
            width: 1,
            height: 20,
            height_metres: height,
        }];
        let at = Point { x: 10.5, y: 10.5 };
        let man = hold_soldier(RIFLEMAN, 0, "test-instant-infantry", at, None);
        let mut units = vec![crate::unit::Unit::new(man)];
        units[0].combat.behavior = Behavior::Defending;
        units[0].combat.beaten_zone_order = Some((Point { x: 80.5, y: 10.5 }, 2.0));
        crate::combat::execute(&mut units, &map, &mut 5, 1);
        assert_eq!(units[0].combat.shots > 0, fires, "{height} m bank");
    }
}
