//! Where a side runs, from where both sides start.

use super::*;
use crate::test_builders::hold_soldier;

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// The edges two sides choose on a 200 x 120 map, one man each.
fn edges(own: Point, enemy: Point) -> [Edge; 2] {
    let units = [(0, own), (1, enemy)]
        .map(|(side, p)| Unit::new(hold_soldier(side + 1, side, "fr-infantry-1914", p, None)));
    let map = ArenaMap::flat(200, 120);
    [0, 1].map(|side| retreat_edge(&map, &units, side))
}

#[test]
fn a_side_past_the_middle_does_not_run_through_the_enemy() {
    let chosen = edges(at(125.5, 60.5), at(190.5, 60.5));
    assert_eq!(chosen, [Edge::MinX, Edge::MaxX]);
}

/// The north edge is nearest to the man in the middle, but it lies across the enemy's front.
#[test]
fn a_nearer_edge_across_the_front_is_not_taken() {
    let chosen = edges(at(100.5, 20.5), at(30.5, 25.5));
    assert_eq!(chosen, [Edge::MaxX, Edge::MinX]);
}

/// With the enemy on the diagonal, two edges lead away from him and the nearer one is taken.
#[test]
fn a_side_near_a_corner_takes_the_nearer_edge_that_leads_away() {
    let enemy = at(90.5, 90.5);
    assert_eq!(edges(at(10.5, 20.5), enemy)[0], Edge::MinX);
    assert_eq!(edges(at(20.5, 10.5), enemy)[0], Edge::MinY);
}

#[test]
fn sides_on_neighbouring_edges_run_from_each_other() {
    let chosen = edges(at(60.5, 5.5), at(195.5, 60.5));
    assert_eq!(chosen, [Edge::MinX, Edge::MaxX]);
    let chosen = edges(at(150.5, 5.5), at(195.5, 60.5));
    assert_eq!(chosen, [Edge::MinY, Edge::MaxX]);
}

/// Wherever the enemy lies, an edge is found, and running to it takes a man away from him.
#[test]
fn some_edge_always_leads_away() {
    for degrees in 0..360 {
        let (dy, dx) = f64::from(degrees).to_radians().sin_cos();
        let own = at(100.5, 60.5);
        let edge = edges(own, at(own.x + 50.0 * dx, own.y + 50.0 * dy))[0];
        let (ex, ey) = edge.direction();
        assert!(
            -(ex * dx + ey * dy) >= AWAY_COS - 1e-9,
            "enemy at {degrees}"
        );
    }
}

/// Every built-in battle, both battles of the linked ones included.
#[test]
fn nobody_runs_toward_or_across_the_enemy_in_the_built_in_battles() {
    let catalog = crate::definitions::catalog();
    let linked = (catalog.operations.into_iter()).flat_map(|o| [o.setup.first, o.setup.second]);
    let battles = catalog.scenarios.into_iter().map(|p| p.scenario);
    for s in battles.chain(linked) {
        let units: Vec<Unit> = s.units.iter().cloned().map(Unit::new).collect();
        for side in s.factions.iter().map(|f| f.id) {
            let own = mean_start(&units, |f| f == side).unwrap();
            let enemy = mean_start(&units, |f| f != side).unwrap();
            let edge = retreat_edge(&s.map, &units, side);
            let (ex, ey) = edge.direction();
            let away = ex * (own.x - enemy.x) + ey * (own.y - enemy.y);
            assert!(
                away >= AWAY_COS * own.distance(enemy),
                "side {side} runs {edge:?} from {own:?}, the enemy is at {enemy:?}"
            );
        }
    }
}

#[test]
fn a_side_without_an_enemy_takes_the_nearest_edge() {
    let man = Unit::new(hold_soldier(
        1,
        0,
        "fr-infantry-1914",
        at(100.5, 20.5),
        None,
    ));
    assert_eq!(
        retreat_edge(&ArenaMap::flat(200, 120), &[man], 0),
        Edge::MinY
    );
}
