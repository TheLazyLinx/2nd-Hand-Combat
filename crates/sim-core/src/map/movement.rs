//! Movement over terrain: slope and surface speed factors, swept-radius clearance, travel time,
//! and advancing a unit along a segment within a step budget.

use super::*;

#[inline]
pub(super) fn slope_factor(grade: f64) -> f64 {
    if grade.abs() > 0.6 + EPS {
        return 0.0;
    }
    if grade >= 0.0 {
        1.0 / (1.0 + 2.0 * grade)
    } else if grade >= -0.2 {
        1.0 + 0.15 * (-grade) / 0.2
    } else {
        1.15 - 0.6 * (-grade - 0.2) / 0.4
    }
}

#[inline]
pub(super) fn multiplier_t(t: Terrain<'_>, a: Point, b: Point) -> f64 {
    let d = a.distance(b);
    if d < EPS {
        return t.cache.cell_surface(a).move_mult;
    }
    let move_mult = t.cache.cell_surface(point(a, b, 0.5)).move_mult;
    if t.cache.is_flat {
        return move_mult.min(1.3);
    }
    let grade = (ground_height(t.map, b) - ground_height(t.map, a)) / d;
    let slope = slope_factor(grade);
    if slope == 0.0 {
        return 0.0;
    }
    (slope * move_mult).min(1.3)
}

pub(super) fn multiplier(m: &ArenaMap, a: Point, b: Point) -> f64 {
    let d = a.distance(b);
    if d < EPS {
        return surface_definition(surface(m, a)).movement_multiplier;
    }
    let grade = (ground_height(m, b) - ground_height(m, a)) / d;
    let slope = slope_factor(grade);
    if slope == 0.0 {
        return 0.0;
    }
    (slope * surface_definition(surface(m, point(a, b, 0.5))).movement_multiplier).min(1.3)
}

#[inline]
pub(super) fn segment_point_distance(a: Point, b: Point, p: Point) -> f64 {
    nearest_on_segment(a, b, p).distance(p)
}

/// The point of the segment `a` to `b` nearest to `p`.
#[inline]
pub(crate) fn nearest_on_segment(a: Point, b: Point, p: Point) -> Point {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l = dx * dx + dy * dy;
    let t = if l < EPS {
        0.0
    } else {
        ((p.x - a.x) * dx + (p.y - a.y) * dy) / l
    };
    point(a, b, t.clamp(0.0, 1.0))
}

#[inline]
pub(super) fn cell_blocks_sweep(a: Point, b: Point, x: f64, y: f64) -> bool {
    let x1 = x + 1.0;
    let y1 = y + 1.0;
    rect_interval(a, b, x - UNIT_RADIUS + EPS, y, x1 + UNIT_RADIUS - EPS, y1).is_some()
        || rect_interval(a, b, x, y - UNIT_RADIUS + EPS, x1, y1 + UNIT_RADIUS - EPS).is_some()
        || [
            Point { x, y },
            Point { x: x1, y },
            Point { x, y: y1 },
            Point { x: x1, y: y1 },
        ]
        .iter()
        .any(|p| segment_point_distance(a, b, *p) < UNIT_RADIUS - EPS)
}

pub(crate) fn sweep_clear_t(t: Terrain<'_>, a: Point, b: Point) -> bool {
    if blocked_t(t, a) || blocked_t(t, b) {
        return false;
    }
    if !t.cache.has_obstacles {
        return true;
    }
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let w = t.cache.width as i32;
    let h = t.cache.height as i32;
    let pad = UNIT_RADIUS + EPS;

    if dx.abs() >= dy.abs() {
        if dx.abs() < EPS {
            return true;
        }
        let inv_dx = 1.0 / dx;
        let cx_min = ((a.x.min(b.x) - pad).floor() as i32).max(0);
        let cx_max = ((a.x.max(b.x) + pad).floor() as i32).min(w - 1);
        for cx in cx_min..=cx_max {
            let fx = cx as f64;
            let t0 = ((fx - pad - a.x) * inv_dx).clamp(0.0, 1.0);
            let t1 = ((fx + 1.0 + pad - a.x) * inv_dx).clamp(0.0, 1.0);
            let y0 = a.y + dy * t0;
            let y1 = a.y + dy * t1;
            let cy_min = ((y0.min(y1) - pad).floor() as i32).max(0);
            let cy_max = ((y0.max(y1) + pad).floor() as i32).min(h - 1);
            for cy in cy_min..=cy_max {
                if t.cache.occupied[cy as usize * t.cache.width + cx as usize]
                    && cell_blocks_sweep(a, b, fx, cy as f64)
                {
                    return false;
                }
            }
        }
    } else {
        let inv_dy = 1.0 / dy;
        let cy_min = ((a.y.min(b.y) - pad).floor() as i32).max(0);
        let cy_max = ((a.y.max(b.y) + pad).floor() as i32).min(h - 1);
        for cy in cy_min..=cy_max {
            let fy = cy as f64;
            let t0 = ((fy - pad - a.y) * inv_dy).clamp(0.0, 1.0);
            let t1 = ((fy + 1.0 + pad - a.y) * inv_dy).clamp(0.0, 1.0);
            let x0 = a.x + dx * t0;
            let x1 = a.x + dx * t1;
            let cx_min = ((x0.min(x1) - pad).floor() as i32).max(0);
            let cx_max = ((x0.max(x1) + pad).floor() as i32).min(w - 1);
            let row = cy as usize * t.cache.width;
            for cx in cx_min..=cx_max {
                if t.cache.occupied[row + cx as usize] && cell_blocks_sweep(a, b, cx as f64, fy) {
                    return false;
                }
            }
        }
    }
    true
}

pub(crate) fn ground_traversable(m: &ArenaMap, a: Point, b: Point) -> bool {
    let cuts = breaks(m, a, b);
    cuts.as_slice()
        .windows(2)
        .all(|pair| multiplier(m, point(a, b, pair[0]), point(a, b, pair[1])) > 0.0)
}

/// Speed-independent terrain-weighted distance along an already sweep-cleared segment `a -> b`.
/// Divide by a unit's `speed` to obtain travel time in seconds.
pub(crate) fn segment_terrain_distance(t: Terrain<'_>, a: Point, b: Point) -> Option<f64> {
    let cuts = breaks(t.map, a, b);
    let mut dist = 0.0;
    for pair in cuts.as_slice().windows(2) {
        let p = point(a, b, pair[0]);
        let q = point(a, b, pair[1]);
        let speed = multiplier_t(t, p, q);
        if speed <= 0.0 {
            return None;
        }
        dist += p.distance(q) / speed;
    }
    Some(dist)
}

pub(crate) fn travel_time_t(t: Terrain<'_>, a: Point, b: Point, base_speed: f64) -> Option<f64> {
    if base_speed <= 0.0 || !sweep_clear_t(t, a, b) {
        return None;
    }
    segment_terrain_distance(t, a, b).map(|dist| dist / base_speed)
}

/// Single-pass advancement along `a -> b` with time budget `budget`, preserving whole-segment validity.
pub(crate) fn advance_toward_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    budget: f64,
    base_speed: f64,
) -> (Point, f64) {
    if budget <= 0.0 || base_speed <= 0.0 || !sweep_clear_t(t, a, b) {
        return (a, 0.0);
    }
    let cuts = breaks(t.map, a, b);
    let mut spent = 0.0;
    let mut stopped: Option<(Point, f64)> = None;
    for pair in cuts.as_slice().windows(2) {
        let p = point(a, b, pair[0]);
        let q = point(a, b, pair[1]);
        let speed = multiplier_t(t, p, q);
        if speed <= 0.0 {
            return (a, 0.0);
        }
        if stopped.is_none() {
            let time = p.distance(q) / (speed * base_speed);
            if spent + time > budget {
                stopped = Some((point(p, q, (budget - spent) / time), budget));
            } else {
                spent += time;
            }
        }
    }
    stopped.unwrap_or((b, spent))
}
