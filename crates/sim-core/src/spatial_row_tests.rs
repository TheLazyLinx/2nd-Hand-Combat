//! Test for the row-by-row walk of `SpatialGrid::query_hostile_radius`: same men, same order as
//! the cells one by one.

use super::SpatialGrid;
use crate::{test_builders::soldier, types::Point, unit::Unit};

/// Every hostile man in the cells the circle touches, once, in the order of a cell-by-cell
/// walk: a wide query on a wide map, and one cut off by the map's edge.
#[test]
fn hostile_query_walks_the_same_men_in_the_same_order_as_the_cells() {
    let units: Vec<Unit> = (0..300u32)
        .map(|i| {
            let (x, y) = (f64::from(i * 37 % 256), f64::from(i * 53 % 160));
            let at = Point {
                x: x + 0.5,
                y: y + 0.5,
            };
            let mut unit = Unit::new(soldier(i + 1, i % 3, "infantry", at));
            if i % 11 == 0 {
                unit.vitals.hp = 0.0;
            }
            unit
        })
        .collect();
    let mut grid = SpatialGrid::new(256, 160);
    grid.rebuild(&units);
    for (x, y, radius) in [(128.0, 80.0, 60.0), (3.0, 150.0, 90.0), (90.0, 40.0, 5.0)] {
        let center = Point { x, y };
        let (mut hostile, mut all) = (Vec::new(), Vec::new());
        grid.query_hostile_radius(center, radius, 1, |e| hostile.push(e.id));
        grid.query_radius(center, radius, |e| all.push((e.id, e.faction)));
        all.retain(|&(_, faction)| faction != 1);
        assert!(!all.is_empty());
        assert_eq!(hostile, all.iter().map(|e| e.0).collect::<Vec<_>>());
    }
}
