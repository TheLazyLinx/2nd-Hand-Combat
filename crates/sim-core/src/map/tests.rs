//! Unit tests for terrain queries: physical sight over ground and obstacles, directional cover,
//! vegetation cost, slope and surface movement, and exact detection limits.

use super::*;
use crate::terrain::TerrainCache;
fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}
#[test]
fn shared_exposure_preserves_detection_and_directional_protection() {
    let positions = [
        p(1.5, 1.5),
        p(9.5, 6.5),
        p(14.5, 8.5),
        p(16.5, 11.5),
        p(22.5, 13.5),
        p(28.5, 17.5),
        p(3.5, 15.5),
        p(7.5, 13.5),
    ];
    for preset in crate::catalog().maps {
        for a in positions {
            for b in positions {
                for revealed in [false, true] {
                    let expected = if detectable(&preset.map, a, b, revealed) {
                        shot_fraction(&preset.map, a, b)
                    } else {
                        0.0
                    };
                    assert_eq!(
                        exposure(&preset.map, a, b, revealed),
                        expected,
                        "{}: {a:?} -> {b:?}",
                        preset.name
                    );
                }
            }
        }
    }
}
#[test]
fn triangulated_ground_is_continuous_across_diagonal() {
    let mut m = ArenaMap::flat(2, 2);
    m.elevations[4] = 2.0;
    assert!((ground_height(&m, p(0.5, 0.5)) - 1.0).abs() < 1e-8);
    assert!(
        (ground_height(&m, p(0.5, 0.5 - 1e-8)) - ground_height(&m, p(0.5, 0.5 + 1e-8))).abs()
            < 1e-6
    );
}
#[test]
fn low_obstacle_blocks_only_lower_shot_samples() {
    let mut m = ArenaMap::flat(8, 4);
    m.obstacles.push(Obstacle {
        x: 4,
        y: 1,
        width: 1,
        height: 1,
        height_metres: 1.0,
    });
    assert!(clear(&m, p(2.0, 1.5), p(6.0, 1.5)));
    assert!(shot_fraction(&m, p(2.0, 1.5), p(6.0, 1.5)) < 1.0);
    assert!(shot_fraction(&m, p(2.0, 1.5), p(6.0, 1.5)) > 0.0);
}
#[test]
fn ridge_blocks_physical_sight() {
    let mut m = ArenaMap::flat(4, 2);
    for y in 0..=2 {
        m.elevations[y * 5 + 2] = 3.0;
    }
    assert!(!clear(&m, p(0.5, 1.0), p(3.5, 1.0)));
}
#[test]
fn foliage_cost_and_reveal_preserve_physical_sight() {
    let mut m = ArenaMap::flat(120, 3);
    m.surfaces.fill(Surface::Woodland);
    // 104 m through Woodland (x3 = 312 > 300 m spotting) is concealed unless revealed.
    assert!(!detectable(&m, p(1.0, 1.5), p(105.0, 1.5), false));
    assert!(detectable(&m, p(1.0, 1.5), p(105.0, 1.5), true));
    assert!(detectable(&m, p(1.0, 1.5), p(2.5, 1.5), false));
    m.obstacles.push(Obstacle {
        x: 50,
        y: 1,
        width: 1,
        height: 1,
        height_metres: 3.0,
    });
    assert!(!detectable(&m, p(1.0, 1.5), p(105.0, 1.5), true));
}
#[test]
fn swept_radius_and_segment_speed_are_applied() {
    let mut m = ArenaMap::flat(8, 4);
    m.obstacles.push(Obstacle {
        x: 3,
        y: 1,
        width: 1,
        height: 1,
        height_metres: 1.0,
    });
    assert!(travel_time(&m, p(1.0, 0.8), p(6.0, 0.8)).is_none());
    assert!(travel_time(&m, p(1.0, 0.75), p(6.0, 0.75)).is_some());
    m.surfaces.fill(Surface::Road);
    let t = travel_time(&m, p(1.0, 3.0), p(6.0, 3.0)).unwrap();
    assert!((t - 5.0 / (crate::definitions::SPEED * 1.15)).abs() < 1e-8);
    let (end, spent) = advance_toward(&m, p(1.0, 3.0), p(6.0, 3.0), 1.0);
    assert!(
        (end.x - (1.0 + crate::definitions::SPEED * 1.15)).abs() < 1e-8
            && (spent - 1.0).abs() < 1e-8
    );
}
#[test]
fn steep_slope_cannot_be_crossed() {
    let mut m = ArenaMap::flat(3, 2);
    for y in 0..=2 {
        m.elevations[y * 4 + 1] = 1.0;
    }
    assert!(travel_time(&m, p(0.25, 0.5), p(1.0, 0.5)).is_none());
}
#[test]
fn exact_detection_limit_across_grid_corners() {
    let range = crate::definitions::default_unit_spec().spotting_range;
    let m = ArenaMap::flat(250, 250);
    let a = p(1.0, 1.0);
    let b = p(1.0 + range / 2.0_f64.sqrt(), 1.0 + range / 2.0_f64.sqrt());
    assert!(detectable(&m, a, b, false));
    assert!(!detectable(&m, a, p(b.x + 0.01, b.y + 0.01), false));
}
#[test]
fn depressed_target_is_hidden_by_ground() {
    let mut m = ArenaMap::flat(8, 4);
    for y in 0..=4 {
        for x in 6..=8 {
            m.elevations[y * 9 + x] = -4.0;
        }
    }
    assert!(!clear(&m, p(1.0, 1.5), p(6.5, 1.5)));
}
#[test]
fn elevated_observer_sees_over_full_obstacle() {
    let mut m = ArenaMap::flat(8, 4);
    for y in 0..=4 {
        for x in 0..=2 {
            m.elevations[y * 9 + x] = 4.0;
        }
    }
    m.obstacles.push(Obstacle {
        x: 4,
        y: 1,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    assert!(clear(&m, p(1.0, 1.5), p(7.0, 1.5)));
    assert!(!clear(&m, p(3.5, 1.5), p(7.0, 1.5)));
}
#[test]
fn partial_cover_is_directional_and_full_cover_blocks_both_directions() {
    let mut m = ArenaMap::flat(8, 5);
    m.obstacles.push(Obstacle {
        x: 4,
        y: 1,
        width: 1,
        height: 1,
        height_metres: 0.9,
    });
    let a = p(2.0, 1.5);
    let b = p(6.0, 1.5);
    let partial = shot_fraction(&m, a, b);
    assert!(partial > 0.0 && partial < 1.0);
    assert_eq!(shot_fraction(&m, p(5.5, 3.5), b), 1.0);
    m.obstacles[0].height_metres = 2.4;
    assert_eq!(shot_fraction(&m, a, b), 0.0);
    assert_eq!(shot_fraction(&m, b, a), 0.0);
}
#[test]
fn grazing_obstacle_corner_blocks_sight_in_both_directions() {
    let mut m = ArenaMap::flat(8, 5);
    m.obstacles.push(Obstacle {
        x: 3,
        y: 2,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    let a = p(2.0, 3.0);
    let b = p(4.0, 1.0);
    assert!(!clear(&m, a, b));
    assert!(!clear(&m, b, a));
    assert!(clear(&m, p(2.0, 2.99), p(4.0, 0.99)));
}
#[test]
fn canopy_cost_integrates_crossings_within_triangles() {
    let mut m = ArenaMap::flat(6, 3);
    m.surfaces.fill(Surface::Brush);
    for y in 0..=3 {
        for (x, h) in [(1, 0.0), (2, -0.2), (3, -0.4), (4, -0.2), (5, 0.0)] {
            m.elevations[y * 7 + x] = h;
        }
    }
    assert!((spotting_cost(&m, p(1.0, 1.5), p(5.0, 1.5)) - 6.0).abs() < 1e-8);
}
#[test]
fn slope_multipliers_and_cap_follow_direction() {
    let mut m = ArenaMap::flat(4, 2);
    for y in 0..=2 {
        for x in 0..=4 {
            m.elevations[y * 5 + x] = 0.2 * x as f64;
        }
    }
    assert!((movement_multiplier(&m, p(1.0, 0.5), p(2.0, 0.5)) - 1.0 / 1.4).abs() < 1e-8);
    assert!((movement_multiplier(&m, p(2.0, 0.5), p(1.0, 0.5)) - 1.15).abs() < 1e-8);
    m.surfaces.fill(Surface::Road);
    assert!((movement_multiplier(&m, p(2.0, 0.5), p(1.0, 0.5)) - 1.3).abs() < 1e-8);
    for y in 0..=2 {
        for x in 0..=4 {
            m.elevations[y * 5 + x] = 0.6 * x as f64;
        }
    }
    m.surfaces.fill(Surface::Open);
    assert!((movement_multiplier(&m, p(2.0, 0.5), p(1.0, 0.5)) - 0.55).abs() < 1e-8);
    assert!(travel_time(&m, p(1.0, 0.5), p(2.0, 0.5)).is_some());
    for y in 0..=2 {
        for x in 0..=4 {
            m.elevations[y * 5 + x] = 0.61 * x as f64;
        }
    }
    assert!(travel_time(&m, p(1.0, 0.5), p(2.0, 0.5)).is_none());
    assert!(travel_time(&m, p(1.5, 0.5), p(1.5, 1.5)).is_some());
}
#[test]
fn movement_integrates_road_mud_boundary_without_overshoot() {
    let mut m = ArenaMap::flat(4, 2);
    for y in 0..2 {
        m.surfaces[y * 4 + 1] = Surface::Road;
        m.surfaces[y * 4 + 2] = Surface::Mud;
    }
    let a = p(1.5, 0.5);
    let b = p(2.5, 0.5);
    let speed = crate::definitions::SPEED;
    let expected = 0.5 / (speed * 1.15) + 0.5 / (speed * 0.6);
    assert!((travel_time(&m, a, b).unwrap() - expected).abs() < 1e-8);
    let (q, used) = advance_toward(&m, a, b, 0.5 / (speed * 1.15));
    assert!((q.x - 2.0).abs() < 1e-8 && (used - 0.5 / (speed * 1.15)).abs() < 1e-8);
    let (q, used) = advance_toward(&m, a, b, 10.0);
    assert_eq!(q, b);
    assert!((used - expected).abs() < 1e-8);
}
#[test]
fn asymmetric_eye_heights_integrate_vegetation_crossing_on_flat_ground() {
    let mut m = ArenaMap::flat(8, 3);
    m.surfaces.fill(Surface::Brush); // veg_height = 1.8, spot_mult = 2.0
    let cache = TerrainCache::without_neighbors(&m);
    let terrain = cache.view(&m);
    let low = Body::upright(crate::definitions::default_unit_spec()); // eye_height = 1.6
    let tall = Body::upright(crate::definitions::unit_spec("test-scout").unwrap()); // eye_height = 2.2
                                                                                    // Ray goes linearly from z=1.6 to z=2.2 across 6 m: crosses 1.8 m at 1/3 of the distance (2 m below canopy).
    let cost = spotting_cost_t(terrain, p(1.0, 1.5), p(7.0, 1.5), low, tall);
    let expected = 6.0 * (1.0 + (2.0 - 1.0) * (1.0 / 3.0));
    assert!(
        (cost - expected).abs() < 1e-8,
        "expected {expected}, got {cost}"
    );
}
