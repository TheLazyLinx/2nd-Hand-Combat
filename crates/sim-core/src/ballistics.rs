//! 3D traced shot resolution and dispersed grenade ballistics (ADR 0009).
//!
//! Reuses `map.rs`'s allocation-free grid break points and `SpatialGrid::query_segment` so every
//! shot traces in 3D against ground, obstacles, living soldier cylinders (any faction except the
//! shooter), and vegetation stop chances with first-hit collision order and zero per-shot heap
//! allocations.

use crate::{
    consumables,
    definitions::UnitSpec,
    dispersion,
    map::{self, EPS},
    spatial::SpatialGrid,
    terrain::Terrain,
    types::{ImpactKind, Point},
    unit::Unit,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShotTrace {
    pub impact: Point,
    pub kind: ImpactKind,
    pub hit_unit_idx: Option<usize>,
    /// Impact height above ground on the struck soldier cylinder (ADR 0023 §3).
    pub hit_height_above_ground: Option<f64>,
    /// Point `0.05 m` back along the round's path from the impact, and its height above ground,
    /// used to test whether a nearby soldier is on the shooter's side of what stopped the round.
    pub approach: Point,
    pub approach_height: f64,
}

/// A living body the traced round passed close to before it stopped (ADR 0014 §4).
#[derive(Clone, Copy, Debug)]
pub(crate) struct NearMiss {
    pub unit_idx: usize,
    /// Gap between the traced segment and the body cylinder (metres).
    pub distance: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct ShotParams {
    pub shooter_idx: usize,
    pub aim_pos: Point,
    pub aim_height: f64,
    pub max_range: f64,
    pub sigma_rad: f64,
    /// Near-miss collection pad (metres); `0.0` disables collection (legacy path unchanged).
    pub suppression_pad: f64,
}

#[derive(Clone, Copy)]
struct RaySegment {
    a: Point,
    b: Point,
    z0: f64,
    dz_total: f64,
    s_max: f64,
}

#[inline]
fn clip_ray_to_map(origin: Point, dx: f64, dy: f64, max_range: f64, w: f64, h: f64) -> f64 {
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
fn linear_obstacle_hit(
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
        - (ray.z0 + ray.dz_total * u0);
    if f0 >= -EPS {
        return Some(u0);
    }
    let f1 = terrain
        .cache
        .ground_height(terrain.map, map::point(ray.a, ray.b, u1))
        + oh
        - (ray.z0 + ray.dz_total * u1);
    if f1 >= -EPS {
        let denom = f1 - f0;
        if denom.abs() > EPS {
            return Some(u0 + (u1 - u0) * (-f0) / denom);
        }
        return Some(u1);
    }
    None
}

fn first_ground_hit(terrain: Terrain<'_>, ray: RaySegment, cuts: &[f64]) -> Option<f64> {
    if terrain.cache.is_flat {
        let g = terrain.cache.flat_elevation;
        if ray.z0 < g - EPS {
            return Some(0.0);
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
    let mut prev_d = ray.z0 + ray.dz_total * prev_t
        - map::ground_height(terrain.map, map::point(ray.a, ray.b, prev_t));
    if prev_d < -EPS {
        return Some(prev_t);
    }
    for &t in &cuts[1..] {
        let d = ray.z0 + ray.dz_total * t
            - map::ground_height(terrain.map, map::point(ray.a, ray.b, t));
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

fn first_obstacle_hit(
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

#[inline]
fn ray_cylinder_hit(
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

    if ray.dz_total.abs() < EPS {
        if ray.z0 >= z_min - EPS && ray.z0 <= z_max + EPS {
            Some(t_xy_lo)
        } else {
            None
        }
    } else {
        let tz0 = (z_min - ray.z0) / ray.dz_total;
        let tz1 = (z_max - ray.z0) / ray.dz_total;
        let t_lo = t_xy_lo.max(tz0.min(tz1));
        let t_hi = t_xy_hi.min(tz0.max(tz1));
        (t_lo <= t_hi + EPS).then_some(t_lo.clamp(0.0, max_t))
    }
}

fn first_vegetation_stop(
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
            - (ray.z0 + ray.dz_total * t0);
        let d1 = terrain
            .cache
            .ground_height(terrain.map, map::point(ray.a, ray.b, t1))
            + cell.veg_height
            - (ray.z0 + ray.dz_total * t1);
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

/// Traces a single dispersed 3D shot from the shooter's muzzle toward `(aim_pos, aim_height)` and
/// returns the first hit along the ray among living bodies, obstacles, ground, vegetation, or
/// maximum trace range.
///
/// When `params.suppression_pad > 0`, also fills `near_misses` with bodies whose closest approach
/// lies strictly before the final stopping point (so nobody behind the wall that stopped the round
/// is listed), excluding the shooter and the body hit. Widening the strip never changes the hit:
/// the cylinder test and the lower-ID tie-break are independent of visit order.
pub(crate) fn trace_shot(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    params: ShotParams,
    rng: &mut u64,
    near_misses: &mut Vec<NearMiss>,
) -> ShotTrace {
    let muzzle_height = units[params.shooter_idx].def.muzzle_height;
    trace_shot_from_muzzle(
        units,
        spatial,
        terrain,
        params,
        muzzle_height,
        rng,
        near_misses,
    )
}

/// Like `trace_shot`, but traces from an explicit `muzzle_height` above shooter ground (used by
/// emplaced crew-served mounts whose sled/tripod height differs from standing infantry; ADR 0022).
pub(crate) fn trace_shot_from_muzzle(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    params: ShotParams,
    muzzle_height: f64,
    rng: &mut u64,
    near_misses: &mut Vec<NearMiss>,
) -> ShotTrace {
    near_misses.clear();
    let shooter = &units[params.shooter_idx];
    let a = shooter.nav.position;
    let z0 = terrain.cache.ground_height(terrain.map, a) + muzzle_height;
    let aim_z = terrain.cache.ground_height(terrain.map, params.aim_pos) + params.aim_height;

    let vx = params.aim_pos.x - a.x;
    let vy = params.aim_pos.y - a.y;
    let vz = aim_z - z0;
    let dh = vx.hypot(vy);
    let dist = (dh * dh + vz * vz).sqrt();
    let (fx, fy, fz) = if dist > EPS {
        (vx / dist, vy / dist, vz / dist)
    } else {
        (1.0, 0.0, 0.0)
    };
    let (rx, ry) = if dh > EPS {
        (-vy / dh, vx / dh)
    } else {
        (0.0, 1.0)
    };
    // Local up = f × r (with r_z = 0), so u_z = (fx*ry - fy*rx) = dh / dist >= 0 points upward.
    let ux = -ry * fz;
    let uy = rx * fz;
    let uz = fx * ry - fy * rx;

    let (err_h, err_v) = dispersion::sample_angular_error(rng, params.sigma_rad);
    let (sh, ch) = err_h.sin_cos();
    let (sv, cv) = err_v.sin_cos();
    let dir_x = cv * (ch * fx + sh * rx) + sv * ux;
    let dir_y = cv * (ch * fy + sh * ry) + sv * uy;
    let dir_z = cv * fz * ch + sv * uz;

    let w = terrain.map.width as f64;
    let h = terrain.map.height as f64;
    let s_max = clip_ray_to_map(a, dir_x, dir_y, params.max_range, w, h);
    if s_max <= EPS {
        return ShotTrace {
            impact: a,
            kind: ImpactKind::MaxRange,
            hit_unit_idx: None,
            hit_height_above_ground: None,
            approach: a,
            approach_height: shooter.def.muzzle_height,
        };
    }

    let b = Point {
        x: (a.x + s_max * dir_x).clamp(0.0, w),
        y: (a.y + s_max * dir_y).clamp(0.0, h),
    };
    let ray = RaySegment {
        a,
        b,
        z0,
        dz_total: s_max * dir_z,
        s_max,
    };
    let cuts = map::breaks(terrain.map, a, b);

    let mut best_t = 1.0;
    let mut best_kind = ImpactKind::MaxRange;
    let mut best_unit: Option<usize> = None;
    let mut best_unit_id = u32::MAX;

    if let Some(t_g) = first_ground_hit(terrain, ray, cuts.as_slice()) {
        if t_g < best_t {
            best_t = t_g;
            best_kind = ImpactKind::Ground;
        }
    }
    if let Some(t_o) = first_obstacle_hit(terrain, ray, cuts.as_slice(), best_t) {
        if t_o < best_t {
            best_t = t_o;
            best_kind = ImpactKind::Obstacle;
        }
    }

    let b_clipped = map::point(a, b, best_t);
    let collect = params.suppression_pad > 0.0;
    let strip = if collect {
        params.suppression_pad.max(0.5)
    } else {
        0.5
    };
    // Candidate near misses as (unit index, closest-approach parameter, gap); filtered below.
    let mut candidates: [(usize, f64, f64); 64] = [(0, 0.0, 0.0); 64];
    let mut candidate_count = 0usize;
    spatial.query_segment(a, b_clipped, strip, |entry| {
        let idx = entry.index();
        if idx == params.shooter_idx {
            return;
        }
        let target = &units[idx];
        let g = terrain.cache.ground_height(terrain.map, entry.position);
        if collect && target.morale.is_some() && candidate_count < candidates.len() {
            if let Some((t_near, gap)) = closest_approach(ray, entry.position, g, target.def) {
                if t_near < best_t - 1e-9 && gap < params.suppression_pad {
                    candidates[candidate_count] = (idx, t_near, gap);
                    candidate_count += 1;
                }
            }
        }
        let Some(t_hit) = ray_cylinder_hit(
            ray,
            entry.position,
            target.def.body_radius,
            g,
            g + target.def.body_height,
            best_t,
        ) else {
            return;
        };
        if t_hit < best_t - 1e-12
            || ((t_hit - best_t).abs() <= 1e-12
                && best_kind == ImpactKind::Soldier
                && entry.id < best_unit_id)
        {
            best_t = t_hit;
            best_kind = ImpactKind::Soldier;
            best_unit = Some(idx);
            best_unit_id = entry.id;
        }
    });

    if let Some(t_veg) = first_vegetation_stop(terrain, ray, cuts.as_slice(), best_t, rng) {
        best_t = t_veg;
        best_kind = ImpactKind::Vegetation;
        best_unit = None;
    }

    for &(idx, t_near, gap) in &candidates[..candidate_count] {
        if t_near < best_t - 1e-9 && Some(idx) != best_unit {
            near_misses.push(NearMiss {
                unit_idx: idx,
                distance: gap,
            });
        }
    }

    let impact = map::point(a, b, best_t);
    let hit_height_above_ground = best_unit.map(|idx| {
        (ray.z0 + ray.dz_total * best_t)
            - terrain
                .cache
                .ground_height(terrain.map, units[idx].nav.position)
    });
    let t_back = (best_t - 0.05 / s_max).max(0.0);
    let approach = map::point(a, b, t_back);
    let approach_height =
        ray.z0 + ray.dz_total * t_back - terrain.cache.ground_height(terrain.map, approach);
    ShotTrace {
        impact,
        kind: best_kind,
        hit_unit_idx: best_unit,
        hit_height_above_ground,
        approach,
        approach_height,
    }
}

/// Closest approach of the ray to a body's vertical axis: returns the ray parameter (strictly
/// after the muzzle) and the gap between the ray and the body cylinder, or `None` when the
/// closest point lies at or behind the muzzle.
#[inline]
fn closest_approach(ray: RaySegment, p: Point, ground: f64, def: &UnitSpec) -> Option<(f64, f64)> {
    let dx = ray.b.x - ray.a.x;
    let dy = ray.b.y - ray.a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= EPS {
        return None;
    }
    let t = ((p.x - ray.a.x) * dx + (p.y - ray.a.y) * dy) / len_sq;
    if t <= 0.0 {
        return None;
    }
    let t = t.min(1.0);
    let cx = ray.a.x + dx * t;
    let cy = ray.a.y + dy * t;
    let dh = (p.x - cx).hypot(p.y - cy);
    let z = ray.z0 + ray.dz_total * t;
    let dz = (ground - z).max(z - (ground + def.body_height)).max(0.0);
    Some((t, (dh.hypot(dz) - def.body_radius).max(0.0)))
}

/// Computes a dispersed grenade landing point (`sigma = sigma_ang * throw_distance`).
/// Lobbed throws do not collide with obstacles in flight; if the landing point falls inside an
/// occupied obstacle cell, it stops just outside the obstacle face on the aim side.
pub(crate) fn grenade_landing(
    terrain: Terrain<'_>,
    aim_pos: Point,
    throw_distance: f64,
    sigma_ang: f64,
    rng: &mut u64,
) -> Point {
    let (zx, zy) = dispersion::sample_standard_normal_pair(rng);
    let sigma_pos = sigma_ang * throw_distance;
    let w = terrain.map.width as f64;
    let h = terrain.map.height as f64;
    let raw = Point {
        x: (aim_pos.x + zx * sigma_pos).clamp(0.01, (w - 0.01).max(0.01)),
        y: (aim_pos.y + zy * sigma_pos).clamp(0.01, (h - 0.01).max(0.01)),
    };
    if !terrain.cache.has_obstacles {
        return raw;
    }
    let rx = (raw.x.floor() as usize).min(terrain.cache.width - 1);
    let ry = (raw.y.floor() as usize).min(terrain.cache.height - 1);
    if !terrain.cache.occupied[ry * terrain.cache.width + rx] {
        return raw;
    }
    // Pull back along aim_pos -> raw to just before entering the occupied obstacle cell.
    let fx = rx as f64;
    let fy = ry as f64;
    if let Some((lo, _)) = map::rect_interval(aim_pos, raw, fx, fy, fx + 1.0, fy + 1.0) {
        let len = aim_pos.distance(raw);
        let backoff = if len > EPS { (1e-3 / len).min(lo) } else { 0.0 };
        let t = (lo - backoff).max(0.0);
        return map::point(aim_pos, raw, t);
    }
    aim_pos
}

/// True when fragments from 0.3 m above `landing` have a clear path to any of the victim's body
/// sample heights (obstacles and ground block fragments; vegetation does not).
#[inline]
pub(crate) fn blast_reaches(
    terrain: Terrain<'_>,
    landing: Point,
    victim_pos: Point,
    victim_def: &UnitSpec,
) -> bool {
    map::any_target_ray_clear_t(
        terrain,
        landing,
        victim_pos,
        consumables::BLAST_HEIGHT,
        victim_def.target_heights,
    )
}
