//! The command area: a circle round a squad in earshot, an oval of the same size along one that is
//! strung out; and a leader sent back by his wound hands over.

use super::*;
use crate::{definitions::STEP, types::*, Battle};

const HERE: Point = Point { x: 50.0, y: 50.0 };

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// The area of a leader at `HERE` whose men stand `men` metres from him.
fn area(men: &[(f64, f64)]) -> CommandArea {
    let mut apart: Vec<Point> = men
        .iter()
        .map(|&(x, y)| at(HERE.x + x, HERE.y + y))
        .collect();
    let mut together = Vec::new();
    gather(HERE, &mut apart, &mut together);
    CommandArea::over(HERE, &together)
}

/// How far away a man `(x, y)` metres off counts for a voice of 12 m.
fn counts_as(area: CommandArea, x: f64, y: f64) -> f64 {
    area.distance(HERE, at(HERE.x + x, HERE.y + y), 12.0)
}

#[test]
fn a_squad_in_earshot_keeps_the_circle() {
    let line = area(&[(0.0, -10.0), (0.0, -5.0), (0.0, 5.0), (0.0, 10.0)]);
    assert_eq!(line.stretch(12.0), 1.0);
    assert_eq!(counts_as(line, 11.0, 0.0), 11.0);
    assert_eq!(CommandArea::default().stretch(12.0), 1.0);
}

#[test]
fn a_line_too_long_for_the_circle_is_covered_by_an_oval_of_the_same_size() {
    for (x, y) in [(0.0, 1.0), (1.0, 0.0), (0.6, 0.8), (0.6, -0.8)] {
        let along = |m: f64| (x * m, y * m);
        let line = area(&[along(-20.0), along(-10.0), along(10.0), along(20.0)]);
        assert!(counts_as(line, 20.0 * x, 20.0 * y) <= 12.0, "the end hears");
        assert!(counts_as(line, 28.0 * x, 28.0 * y) > 12.0);
        // Across the line he carries as much less far as he carries farther along it.
        let stretch = line.stretch(12.0);
        assert!((1.6..=2.0).contains(&stretch));
        let edge = 12.0 / stretch;
        assert!(counts_as(line, edge * 0.99 * y, -edge * 0.99 * x) < 12.0);
        assert!(counts_as(line, edge * 1.01 * y, -edge * 1.01 * x) > 12.0);
    }
}

#[test]
fn the_oval_loses_nobody_beside_the_leader() {
    let line = [(-20.0, 0.0), (-10.0, 0.0), (10.0, 0.0), (20.0, 0.0)];
    let squad = area(&[&line[..], &[(0.0, 10.0)]].concat());
    assert!(squad.stretch(12.0) > 1.0);
    assert!(counts_as(squad, 0.0, 10.0) <= 12.0 + 1e-9);
    // Men farther off to both sides than he can call leave the circle as it is.
    let block = area(&[&line[..], &[(0.0, 14.0), (0.0, -14.0)]].concat());
    assert_eq!(block.stretch(12.0), 1.0);
}

#[test]
fn a_man_who_has_strayed_does_not_draw_the_voice_after_him() {
    let stray = area(&[(5.0, 0.0), (-5.0, 0.0), (22.0, 0.0)]);
    assert_eq!(stray.stretch(12.0), 1.0);
}

/// Four riflemen in a line 12 m apart along x under `doctrine`, led by the first, and an enemy
/// behind a wall.
fn squad(doctrine: DoctrineOverrides) -> Battle {
    let mut map = ArenaMap::flat(200, 50);
    map.obstacles.push(Obstacle {
        x: 180,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let mut units: Vec<UnitPlacement> = (1..=4)
        .map(|id| UnitPlacement {
            group: Some(1),
            doctrine: doctrine.clone(),
            ..crate::test_builders::soldier(
                id,
                0,
                "fr-infantry-1914",
                at(48.5 + 12.0 * f64::from(id), 25.5),
            )
        })
        .collect();
    units.push(crate::test_builders::hold_soldier(
        100,
        1,
        "de-infantry-1914",
        at(195.5, 25.5),
        None,
    ));
    Battle::new(Scenario {
        groups: vec![GroupDefinition {
            id: 1,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        ..crate::test_builders::scenario(map, units)
    })
    .unwrap()
}

#[test]
fn in_the_din_a_strung_out_squad_hears_its_leader_farther_along_the_line() {
    let mut battle = squad(DoctrineOverrides {
        mission: Some(Mission::Hold),
        ..Default::default()
    });
    battle.step();
    for u in battle.units_mut_for_test() {
        u.local_noise = 100.0;
    }
    let units = battle.units_for_test();
    let voice = effective_voice_range(&units[1], &units[0]);
    let apart = units[1].nav.position.distance(units[0].nav.position);
    assert!(voice < apart, "{voice:.1} m would not reach {apart:.1} m");
    assert!(hears(&units[1], &units[0]));
    assert!(!hears(&units[0], &units[1]), "only the leader's call");
}

/// The squad's leader after `wounded` men are down to 40 of 100, below their fall-back line of 50.
fn leader_with_wounded(wounded: &[u32]) -> (Battle, Option<u32>) {
    let mut battle = squad(DoctrineOverrides {
        fallback_hp: Some(50.0),
        initiative: Some(Initiative::Low),
        formation: Some(Formation::SkirmishLine),
        mission: Some(Mission::Hold),
        ..Default::default()
    });
    battle.step();
    for u in battle.units_mut_for_test() {
        if wounded.contains(&u.placement.id) {
            u.vitals.hp = 40.0;
        }
    }
    battle.step();
    let leader = battle.acting_leader(1);
    (battle, leader)
}

#[test]
fn a_leader_whose_wound_sends_him_back_hands_over() {
    assert_eq!(leader_with_wounded(&[]).1, Some(1));
    assert_eq!(leader_with_wounded(&[1]).1, Some(2));
    assert_eq!(leader_with_wounded(&[2]).1, Some(1));
    // With nobody fit to take over, the listed leader keeps the squad.
    assert_eq!(leader_with_wounded(&[1, 2, 3, 4]).1, Some(1));
}

#[test]
fn the_squad_stays_when_its_leader_goes_back() {
    let (mut battle, _) = leader_with_wounded(&[1]);
    let before: Vec<Point> = battle.units_for_test()[1..4]
        .iter()
        .map(|u| u.nav.position)
        .collect();
    for _ in 0..(30.0 / STEP) as u32 {
        battle.step();
    }
    let mean = |now: &[Unit]| -> f64 {
        let gone = now.iter().zip(&before).map(|(u, b)| b.x - u.nav.position.x);
        gone.sum::<f64>() / 3.0
    };
    let back = mean(&battle.units_for_test()[1..4]);
    assert!(back.abs() < 8.0, "the squad went back {back:.1} m");
}
