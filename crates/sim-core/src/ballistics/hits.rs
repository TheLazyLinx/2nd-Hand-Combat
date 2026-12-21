//! Ray intersection tests for one traced shot: map clipping, ground, obstacles, soldier
//! cylinders, rifle-pit berms (ADR 0031 §5), and vegetation stop chances, each returning the
//! first hit distance along the ray.
//!
//! An arced round (ADR 0030) is evaluated with `RaySegment::z` at the grid break points and
//! taken as straight between neighbouring ones (a chord at most one cell long, where the arc
//! departs from it by well under a millimetre); a soldier cylinder is crossed along the chord
//! through it. A straight ray keeps the exact linear solutions.

use super::*;

#[inline]
pub(super) fn clip_ray_to_map(
    origin: Point,
    dx: f64,
    dy: f64,
    max_range: f64,
    w: f64,
    h: f64,
) -> f64 {
    let mut s_max = max_range;
    if dx > EPS {
        s_max = s_max.min((w - origin.x) / dx);
    } else if dx < -EPS {
        s_max = s_max.min((0.0 - origin.x) / dx);
    }
    if dy > EPS {
        s_max = s_max.min((h - origin.y) / dy);
    } else if dy < -EPS {
        s_max = s_max.min((0.0 - origin.y) / dy);
    }
    s_max.max(0.0)
}

#[inline]
pub(super) fn linear_obstacle_hit(
    terrain: Terrain<'_>,
    ray: RaySegment,
    oh: f64,
    u0: f64,
    u1: f64,
) -> Option<f64> {
    let f0 = terrain
        .cache
        .ground_height(terrain.map, map::point(ray.a, ray.b, u0))
        + oh
        - ray.z(u0);
    if f0 >= -EPS {
        return Some(u0);
    }
    let f1 = terrain
        .cache
        .ground_height(terrain.map, map::point(ray.a, ray.b, u1))
        + oh
        - ray.z(u1);
    if f1 >= -EPS {
        let denom = f1 - f0;
        if denom.abs() > EPS {
            return Some(u0 + (u1 - u0) * (-f0) / denom);
        }
        return Some(u1);
    }
    None
}

pub(super) fn first_ground_hit(terrain: Terrain<'_>, ray: RaySegment, cuts: &[f64]) -> Option<f64> {
    if terrain.cache.is_flat {
        let g = terrain.cache.flat_elevation;
        if ray.z0 < g - EPS {
            return Some(0.0);
        }
        if !ray.arc.is_straight() {
            return arc_crosses_level(ray, g);
        }
        if ray.dz_total < -EPS {
            let t = (g - ray.z0) / ray.dz_total;
            if (0.0..=1.0).contains(&t) {
                return Some(t);
            }
        }
        return None;
    }
    let mut prev_t = cuts[0];
    let mut prev_d =
        ray.z(prev_t) - map::ground_height(terrain.map, map::point(ray.a, ray.b, prev_t));
    if prev_d < -EPS {
        return Some(prev_t);
    }
    for &t in &cuts[1..] {
        let d = ray.z(t) - map::ground_height(terrain.map, map::point(ray.a, ray.b, t));
        if d < -EPS {
            let denom = prev_d - d;
            if denom.abs() > EPS {
                return Some(prev_t + (t - prev_t) * prev_d / denom);
            }
            return Some(t);
        }
        prev_t = t;
        prev_d = d;
    }
    None
}

/// Where an arced round that starts at or above the flat ground level `g` first reaches it.
/// The arc is concave (it only ever curves down), so it crosses `g` at most once inside the
/// segment, and only when it ends below `g`: found by bisection to a hundredth of a millimetre
/// on a segment up to a kilometre long.
fn arc_crosses_level(ray: RaySegment, g: f64) -> Option<f64> {
    if ray.z(1.0) >= g - EPS {
        return None;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..27 {
        let mid = 0.5 * (lo + hi);
        if ray.z(mid) < g - EPS {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

pub(super) fn first_obstacle_hit(
    terrain: Terrain<'_>,
    ray: RaySegment,
    cuts: &[f64],
    max_t: f64,
) -> Option<f64> {
    let cache = terrain.cache;
    if !cache.has_obstacles {
        return None;
    }
    let w = cache.width as i32;
    let h = cache.height as i32;
    let dx = ray.b.x - ray.a.x;
    let dy = ray.b.y - ray.a.y;
    let pad_x = EPS * dx.abs().max(1.0) * 4.0;
    let pad_y = EPS * dy.abs().max(1.0) * 4.0;
    let mut best = max_t;
    let mut hit = false;

    for &u in cuts {
        if u > best + EPS * 4.0 {
            break;
        }
        let p = map::point(ray.a, ray.b, u);
        let x0 = ((p.x - pad_x).floor() as i32).max(0);
        let x1 = ((p.x + pad_x).floor() as i32).min(w - 1);
        let y0 = ((p.y - pad_y).floor() as i32).max(0);
        let y1 = ((p.y + pad_y).floor() as i32).min(h - 1);
        for cy in y0..=y1 {
            let row = cy as usize * cache.width;
            for cx in x0..=x1 {
                let cell = row + cx as usize;
                if !cache.occupied[cell] {
                    continue;
                }
                let fx = cx as f64;
                let fy = cy as f64;
                let Some((lo, hi)) = map::rect_interval(ray.a, ray.b, fx, fy, fx + 1.0, fy + 1.0)
                else {
                    continue;
                };
                if lo > best {
                    continue;
                }
                let hi_c = hi.min(best);
                let oh = cache.obstacle_height[cell];
                let hit_t = if !cache.is_flat && (dx - dy).abs() > EPS {
                    let diag_t = ((fx - fy) - (ray.a.x - ray.a.y)) / (dx - dy);
                    if diag_t > lo + EPS && diag_t < hi_c - EPS {
                        linear_obstacle_hit(terrain, ray, oh, lo, diag_t)
                            .or_else(|| linear_obstacle_hit(terrain, ray, oh, diag_t, hi_c))
                    } else {
                        linear_obstacle_hit(terrain, ray, oh, lo, hi_c)
                    }
                } else {
                    linear_obstacle_hit(terrain, ray, oh, lo, hi_c)
                };
                if let Some(t_hit) = hit_t {
                    if t_hit < best {
                        best = t_hit;
                        hit = true;
                    }
                }
            }
        }
    }
    hit.then_some(best)
}

/// Where a round about to strike a soldier lying in a finished scrape (`cover`) is stopped by
/// the scrape's spoil berm, or `None` when it passes over the crest or comes from behind the
/// berm. The crest stands `BERM_STANDOFF_M` in front of him toward the shooter, `BERM_HEIGHT_M`
/// above the ground, less `FIRING_EXPOSURE_M` while he is up on his weapon (not `ducked`).
pub(super) fn berm_stop(
    terrain: Terrain<'_>,
    ray: RaySegment,
    center: Point,
    cover: crate::earthworks::ScrapeCover,
    ducked: bool,
) -> Option<f64> {
    use crate::earthworks::{BERM_HEIGHT_M, BERM_STANDOFF_M, FIRING_EXPOSURE_M};
    let dx = ray.b.x - ray.a.x;
    let dy = ray.b.y - ray.a.y;
    let len2 = dx * dx + dy * dy;
    if len2 < EPS * EPS {
        return None;
    }
    if let Some((fx, fy)) = cover.facing {
        // The spoil is thrown up toward the enemy: a shot from behind it finds no berm.
        if (ray.a.x - center.x) * fx + (ray.a.y - center.y) * fy <= 0.0 {
            return None;
        }
    }
    let t_center = ((center.x - ray.a.x) * dx + (center.y - ray.a.y) * dy) / len2;
    let t_berm = t_center - BERM_STANDOFF_M / len2.sqrt();
    if t_berm <= 0.0 {
        return None;
    }
    let crest = if ducked {
        BERM_HEIGHT_M
    } else {
        BERM_HEIGHT_M - FIRING_EXPOSURE_M
    };
    let ground = terrain
        .cache
        .ground_height(terrain.map, map::point(ray.a, ray.b, t_berm));
    (ray.z(t_berm) < ground + crest).then_some(t_berm)
}

/// Where a round from the front strikes a field gun's shield, or `None` when it passes over or
/// beside the plate or comes from behind it (ADR 0034).
pub(super) fn plate_stop(
    terrain: Terrain<'_>,
    ray: RaySegment,
    plate: crate::mounts::Plate,
) -> Option<f64> {
    let t = plate.crossing(ray.a, ray.b)?;
    let ground = terrain
        .cache
        .ground_height(terrain.map, map::point(ray.a, ray.b, t));
    (ray.z(t) < ground + crate::mounts::Plate::TOP_M).then_some(t)
}

#[inline]
pub(super) fn ray_cylinder_hit(
    ray: RaySegment,
    center: Point,
    radius: f64,
    z_min: f64,
    z_max: f64,
    max_t: f64,
) -> Option<f64> {
    let dx = ray.b.x - ray.a.x;
    let dy = ray.b.y - ray.a.y;
    let ox = ray.a.x - center.x;
    let oy = ray.a.y - center.y;
    let qa = dx * dx + dy * dy;
    let (t_xy_lo, t_xy_hi) = if qa < EPS * EPS {
        return None;
    } else {
        let qb = 2.0 * (ox * dx + oy * dy);
        let qc = ox * ox + oy * oy - radius * radius;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let sq = disc.sqrt();
        let t0 = (-qb - sq) / (2.0 * qa);
        let t1 = (-qb + sq) / (2.0 * qa);
        // Require the ray to enter the body cylinder in front of the origin (t0 >= 0) so
        // co-located units sharing a cover cell do not intersect shots at distance zero.
        if t0 < 0.0 || t0 > max_t {
            return None;
        }
        (t0, t1.min(max_t))
    };

    // An arced round crosses the cylinder along its chord from entry to exit.
    let (z0, dz) = if ray.arc.is_straight() {
        (ray.z0, ray.dz_total)
    } else {
        let (z_lo, z_hi) = (ray.z(t_xy_lo), ray.z(t_xy_hi));
        let span = t_xy_hi - t_xy_lo;
        let dz = if span > EPS * EPS {
            (z_hi - z_lo) / span
        } else {
            0.0
        };
        (z_lo - dz * t_xy_lo, dz)
    };
    if dz.abs() < EPS {
        if z0 >= z_min - EPS && z0 <= z_max + EPS {
            Some(t_xy_lo)
        } else {
            None
        }
    } else {
        let tz0 = (z_min - z0) / dz;
        let tz1 = (z_max - z0) / dz;
        let t_lo = t_xy_lo.max(tz0.min(tz1));
        let t_hi = t_xy_hi.min(tz0.max(tz1));
        (t_lo <= t_hi + EPS).then_some(t_lo.clamp(0.0, max_t))
    }
}

pub(super) fn first_vegetation_stop(
    terrain: Terrain<'_>,
    ray: RaySegment,
    cuts: &[f64],
    max_t: f64,
    rng: &mut u64,
) -> Option<f64> {
    let mut tau_budget: Option<f64> = None;
    for pair in cuts.windows(2) {
        let t0 = pair[0];
        if t0 >= max_t - EPS {
            break;
        }
        let t1 = pair[1].min(max_t);
        if t1 <= t0 + EPS {
            continue;
        }
        let mid = 0.5 * (t0 + t1);
        let cell = terrain.cache.cell_surface(map::point(ray.a, ray.b, mid));
        if cell.veg_height <= 0.0 || cell.veg_stop_per_metre <= 0.0 {
            continue;
        }
        // Sub-interval [v0, v1] inside [t0, t1] where the ray lies at or below canopy top.
        let d0 = terrain
            .cache
            .ground_height(terrain.map, map::point(ray.a, ray.b, t0))
            + cell.veg_height
            - ray.z(t0);
        let d1 = terrain
            .cache
            .ground_height(terrain.map, map::point(ray.a, ray.b, t1))
            + cell.veg_height
            - ray.z(t1);
        let (v0, v1) = if d0 >= 0.0 && d1 >= 0.0 {
            (t0, t1)
        } else if d0 < 0.0 && d1 < 0.0 {
            continue;
        } else {
            let crossing = t0 + (t1 - t0) * (d0 / (d0 - d1));
            if d0 >= 0.0 {
                (t0, crossing)
            } else {
                (crossing, t1)
            }
        };
        if v1 <= v0 + EPS {
            continue;
        }
        let budget = tau_budget.get_or_insert_with(|| {
            let u = dispersion::next_uniform(rng).max(f64::MIN_POSITIVE);
            -u.ln()
        });
        let seg_metres = (v1 - v0) * ray.s_max;
        let rate = -((1.0 - cell.veg_stop_per_metre).max(1e-12)).ln();
        let delta_tau = seg_metres * rate;
        if delta_tau >= *budget {
            return Some(v0 + (v1 - v0) * (*budget / delta_tau));
        }
        *budget -= delta_tau;
    }
    None
}
