//! Dispersed grenade landing (lobbed, obstacle-face backoff) and blast line of sight.

use super::*;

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
