//! Dispersed grenade landing (lobbed, obstacle-face backoff), and what a burst reaches.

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

/// A grenade or shell going off: how far it harms, and where its fragments fly from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blast {
    pub at: Point,
    pub radius: f64,
    from: Point,
    /// Height of `from` above the ground there.
    height: f64,
}

impl Blast {
    pub(crate) fn grenade(landing: Point) -> Self {
        Self {
            at: landing,
            radius: consumables::BLAST_RADIUS,
            from: landing,
            height: consumables::BLAST_HEIGHT,
        }
    }

    /// A shell that struck at `at`, with its fragments flying from `from`: just short of a wall
    /// it hit from the side, or the top of one it came down on.
    pub(crate) fn shell(terrain: Terrain<'_>, at: Point, from: Point, radius: f64) -> Self {
        let cache = terrain.cache;
        let x = (from.x.max(0.0) as usize).min(cache.width - 1);
        let y = (from.y.max(0.0) as usize).min(cache.height - 1);
        let cell = y * cache.width + x;
        let top = if cache.occupied[cell] {
            cache.obstacle_height[cell]
        } else {
            0.0
        };
        Self {
            at,
            radius,
            from,
            height: top + consumables::BLAST_HEIGHT,
        }
    }

    /// Whether it burst on an obstacle rather than on the ground.
    pub(crate) fn on_obstacle(&self) -> bool {
        self.at != self.from || self.height > consumables::BLAST_HEIGHT
    }

    /// True when fragments have a clear path to any of the victim's body sample heights
    /// (obstacles and ground block fragments; vegetation does not).
    #[inline]
    pub(crate) fn reaches(&self, terrain: Terrain<'_>, victim_pos: Point, victim: Body) -> bool {
        map::any_target_ray_clear_t(
            terrain,
            self.from,
            victim_pos,
            self.height,
            victim.target_heights(),
        )
    }
}
