//! 3D traced shot resolution and dispersed grenade ballistics (ADR 0009).
//!
//! A round from a weapon with `Ballistics` follows an analytic arc (ADR 0030, `trajectory.rs`):
//! its height is evaluated at the same grid break points, chord by chord, so the trace stays
//! allocation-free. A round without them is the straight ray, bit-identical to before.
//!
//! Reuses `map`'s allocation-free grid break points and `SpatialGrid::query_segment` so every
//! shot traces in 3D against ground, obstacles, living soldier cylinders (any faction except the
//! shooter), and vegetation stop chances with first-hit collision order and zero per-shot heap
//! allocations. `mod.rs` holds the shot types and the trace; `hits.rs` the per-collider ray
//! intersection tests; `grenade.rs` grenade landing and blast line of sight; `trajectory.rs`
//! drop, sight settings and the arc.

use crate::{
    consumables, dispersion,
    map::{self, EPS},
    spatial::SpatialGrid,
    terrain::Terrain,
    types::{ImpactKind, Point},
    unit::{Body, Unit},
};

mod grenade;
mod hits;
mod trajectory;
pub(crate) use grenade::*;
use hits::*;
use trajectory::Arc;
pub(crate) use trajectory::{Ballistics, Sights};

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
    /// The weapon's exterior ballistics; `None` traces a straight ray (ADR 0030).
    pub ballistics: Option<Ballistics>,
    /// The range the firer judges, as a multiple of the true range to the aim point: his sights
    /// and hold are set for it, while the round flies the true distance (ADR 0030 §3).
    pub range_factor: f64,
}

#[derive(Clone, Copy)]
struct RaySegment {
    a: Point,
    b: Point,
    z0: f64,
    dz_total: f64,
    s_max: f64,
    /// Lift and drop over the straight dispersed line (`Arc::STRAIGHT` for a straight ray).
    arc: Arc,
}

impl RaySegment {
    /// The round's height at segment parameter `t` (horizontal fraction from `a` to `b`).
    #[inline]
    fn z(&self, t: f64) -> f64 {
        let z = self.z0 + self.dz_total * t;
        if self.arc.is_straight() {
            z
        } else {
            z + self.arc.offset(t)
        }
    }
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
    let muzzle_height = units[params.shooter_idx].body().muzzle_height();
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
            approach_height: shooter.body().muzzle_height(),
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
        arc: Arc::new(
            params.ballistics,
            dh * params.range_factor,
            (b.x - a.x).hypot(b.y - a.y),
        ),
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
        // A soldier beside a field gun: a round from the front may meet the gun's shield first.
        if let Some(t_plate) = target
            .combat
            .gun_shield
            .and_then(|plate| plate_stop(terrain, ray, plate))
        {
            if t_plate < best_t {
                best_t = t_plate;
                best_kind = ImpactKind::Obstacle;
                best_unit = None;
                best_unit_id = u32::MAX;
            }
        }
        let g = terrain.cache.ground_height(terrain.map, entry.position);
        if collect && target.morale.is_some() && candidate_count < candidates.len() {
            if let Some((t_near, gap)) = closest_approach(ray, entry.position, g, target.body()) {
                if t_near < best_t - 1e-9 && gap < params.suppression_pad {
                    candidates[candidate_count] = (idx, t_near, gap);
                    candidate_count += 1;
                }
            }
        }
        let Some(t_hit) = ray_cylinder_hit(
            ray,
            entry.position,
            target.body().body_radius(),
            g,
            g + target.body().body_height(),
            best_t,
        ) else {
            return;
        };
        // A soldier in a finished rifle-pit scrape: a round low enough meets its berm first.
        if let Some(cover) = target.combat.scrape {
            if let Some(t_berm) = berm_stop(
                terrain,
                ray,
                entry.position,
                cover,
                target.combat.duck.ducked,
            ) {
                if t_berm < best_t {
                    best_t = t_berm;
                    best_kind = ImpactKind::Ground;
                    best_unit = None;
                    best_unit_id = u32::MAX;
                }
                return;
            }
        }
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
        ray.z(best_t)
            - terrain
                .cache
                .ground_height(terrain.map, units[idx].nav.position)
    });
    let t_back = (best_t - 0.05 / s_max).max(0.0);
    let approach = map::point(a, b, t_back);
    let approach_height = ray.z(t_back) - terrain.cache.ground_height(terrain.map, approach);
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
fn closest_approach(ray: RaySegment, p: Point, ground: f64, body: Body) -> Option<(f64, f64)> {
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
    let z = ray.z(t);
    let dz = (ground - z).max(z - (ground + body.body_height())).max(0.0);
    Some((t, (dh.hypot(dz) - body.body_radius()).max(0.0)))
}
