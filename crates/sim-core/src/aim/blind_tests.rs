//! Two magazines at a suspected spot that shows nobody, then no more (ADR 0019, amendment of
//! 25 December 2026).

use crate::{test_builders::hold_soldier, types::*, unit::Unit};

const AT: Point = Point { x: 10.5, y: 10.5 };
const SPOT: Point = Point { x: 150.5, y: 10.5 };

fn rifleman() -> Unit {
    let mut u = Unit::new(hold_soldier(1, 0, "test-instant-infantry", AT, None));
    u.combat.behavior = Behavior::Defending;
    u.doctrine.engagement_distance = 350.0;
    u.doctrine.fire_at_suspected = true;
    u
}

/// Shots `units[0]` fires in `turns` turns, each with fresh word of a man at `spot` and a loaded
/// rifle ready to fire.
fn shots(units: &mut [Unit], spot: Point, turns: u32) -> u32 {
    let map = ArenaMap::flat(220, 60);
    let before = units[0].combat.shots;
    for turn in 0..turns {
        let tick = 200 * (before + turn + 1);
        let u = &mut units[0];
        u.combat.action_cooldown = 0;
        for w in &mut u.combat.weapons {
            let magazine = crate::definitions::weapon_spec(w.weapon).magazine;
            (w.cooldown, w.loaded) = (0, magazine.map_or(0, |m| m.capacity));
        }
        u.perception.remember_for_test(spot, tick);
        crate::combat::execute(units, &map, &mut 5, tick);
    }
    units[0].combat.shots - before
}

/// Two magazines of the rifle he holds.
fn limit(u: &Unit) -> u32 {
    let weapon = u.inventory.held_weapon_spec().unwrap();
    2 * weapon.magazine.unwrap().capacity
}

#[test]
fn he_stops_after_two_magazines_at_a_spot_that_shows_nobody() {
    let mut units = vec![rifleman()];
    let limit = limit(&units[0]);
    assert_eq!(shots(&mut units, SPOT, limit + 5), limit);
}

#[test]
fn a_spot_elsewhere_gets_its_own_rounds() {
    let mut units = vec![rifleman()];
    let limit = limit(&units[0]);
    shots(&mut units, SPOT, limit + 1);
    let near = Point { y: 25.5, ..SPOT };
    assert_eq!(shots(&mut units, near, 3), 0, "15 m off is the same spot");
    let far = Point { y: 45.5, ..SPOT };
    assert_eq!(shots(&mut units, far, 3), 3, "35 m off is another");
}

#[test]
fn an_aimed_shot_at_an_enemy_starts_the_count_again() {
    let mut units = vec![rifleman()];
    let limit = limit(&units[0]);
    assert_eq!(shots(&mut units, SPOT, limit + 1), limit);
    let enemy_at = Point { x: 60.5, y: 10.5 };
    units.push(Unit::new(hold_soldier(
        2,
        1,
        "test-instant-infantry",
        enemy_at,
        None,
    )));
    assert_eq!(shots(&mut units, SPOT, 1), 1, "he shoots the man he sees");
    units.pop();
    assert_eq!(shots(&mut units, SPOT, 3), 3);
}
