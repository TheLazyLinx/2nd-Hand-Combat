//! Unified ray evaluation over terrain, obstacles, and vegetation: eye-to-target sight, clear
//! shots, and the fraction of a shot that clears cover.

use super::*;

/// When `eval_rays_chunked_t` may stop walking a ray batch before its end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RayExit {
    /// Only once every ray is blocked (exhausted): every result is exact.
    Exhausted,
    /// Once ray 0 is blocked (the caller needs it clear); results are exact while ray 0 is clear.
    FirstBlocked,
    /// Once ray 0 or every later ray is blocked (the caller needs ray 0 and at least one later ray
    /// clear). After a stop on the later rays, ray 0's flag is unresolved: check them first.
    FirstOrRestBlocked,
}

/// Coarse-chunk-accelerated ground + obstacle ray evaluator (ADR 0012 §4, M4).
/// Walks 8×8 terrain chunks in increasing parametric `t` order, skipping empty/low chunks in O(1)
/// and exiting immediately once `exit` is met. Matches `oracles.rs` bit-for-bit on flat, hilly,
/// and corner-grazing geometry without pre-building full `breaks()`.
pub(super) fn eval_rays_chunked_t<const N: usize>(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    ray_a: [f64; N],
    ray_b: [f64; N],
    exit: RayExit,
) -> [bool; N] {
    let cache = t.cache;
    let m = t.map;
    struct RayBatch<const N: usize> {
        ray_a: [f64; N],
        ray_b: [f64; N],
        exit: RayExit,
        unblocked: [bool; N],
        open_count: usize,
    }
    impl<const N: usize> RayBatch<N> {
        #[inline]
        fn test(&mut self, u: f64, top: f64, solid: bool) -> bool {
            for idx in 0..N {
                if !self.unblocked[idx] {
                    continue;
                }
                let z = self.ray_a[idx] + (self.ray_b[idx] - self.ray_a[idx]) * u;
                let hit = if solid { top >= z - EPS } else { top > z + EPS };
                if hit {
                    self.unblocked[idx] = false;
                    self.open_count -= 1;
                    let stop = match self.exit {
                        RayExit::Exhausted => self.open_count == 0,
                        RayExit::FirstBlocked => idx == 0 || self.open_count == 0,
                        RayExit::FirstOrRestBlocked => {
                            idx == 0 || self.open_count == usize::from(self.unblocked[0])
                        }
                    };
                    if stop {
                        return false;
                    }
                }
            }
            true
        }
    }

    let mut rays = RayBatch {
        ray_a,
        ray_b,
        exit,
        unblocked: [true; N],
        open_count: N,
    };

    if cache.is_flat
        && (!rays.test(0.0, cache.flat_elevation, false)
            || !rays.test(1.0, cache.flat_elevation, false))
    {
        return rays.unblocked;
    }

    let mut min_z = f64::INFINITY;
    for idx in 0..N {
        if rays.unblocked[idx] {
            min_z = min_z.min(ray_a[idx]).min(ray_b[idx]);
        }
    }
    let need_ground = !cache.is_flat && cache.max_ground > min_z + EPS;
    let need_obstacles = cache.has_obstacles && cache.max_obstacle_top >= min_z - EPS;
    if !need_ground && !need_obstacles {
        return rays.unblocked;
    }

    let w = cache.width as i32;
    let h = cache.height as i32;
    let cw = cache.chunk_width;
    let ch_h = cache.chunk_height;
    let cs = crate::terrain::CHUNK_SIZE as f64;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let pad_x = EPS * dx.abs().max(1.0) * 4.0;
    let pad_y = EPS * dy.abs().max(1.0) * 4.0;

    // Coarse 8×8 chunk grid line crossings in increasing parametric order along [0, 1].
    let mut cx_lines = Lines::new(
        (a.x.min(b.x) / cs).floor().max(0.0) as i64,
        (a.x.max(b.x) / cs).ceil().min(cw as f64) as i64,
        a.x / cs,
        dx / cs,
    );
    let mut cy_lines = Lines::new(
        (a.y.min(b.y) / cs).floor().max(0.0) as i64,
        (a.y.max(b.y) / cs).ceil().min(ch_h as f64) as i64,
        a.y / cs,
        dy / cs,
    );

    let mut t0 = 0.0_f64;
    loop {
        let t1 = loop {
            let (tx, ty) = (cx_lines.peek(), cy_lines.peek());
            let next = match (tx, ty) {
                (Some(x), Some(y)) if x <= y => {
                    cx_lines.bump();
                    x
                }
                (_, Some(y)) => {
                    cy_lines.bump();
                    y
                }
                (Some(x), None) => {
                    cx_lines.bump();
                    x
                }
                (None, None) => break 1.0,
            };
            if next >= 1.0 - EPS {
                break 1.0;
            }
            if next > t0 + EPS {
                break next;
            }
        };

        let x_a = a.x + dx * t0;
        let x_b = a.x + dx * t1;
        let y_a = a.y + dy * t0;
        let y_b = a.y + dy * t1;
        let x_lo = x_a.min(x_b);
        let x_hi = x_a.max(x_b);
        let y_lo = y_a.min(y_b);
        let y_hi = y_a.max(y_b);

        let mut seg_min_z = f64::INFINITY;
        for idx in 0..N {
            if rays.unblocked[idx] {
                let z0 = ray_a[idx] + (ray_b[idx] - ray_a[idx]) * t0;
                let z1 = ray_a[idx] + (ray_b[idx] - ray_a[idx]) * t1;
                seg_min_z = seg_min_z.min(z0).min(z1);
            }
        }

        let ch_x0 = ((((x_lo - pad_x).floor() as i32).clamp(0, w - 1)) as usize
            >> crate::terrain::CHUNK_SHIFT)
            .min(cw - 1);
        let ch_x1 = ((((x_hi + pad_x).floor() as i32).clamp(0, w - 1)) as usize
            >> crate::terrain::CHUNK_SHIFT)
            .min(cw - 1);
        let ch_y0 = ((((y_lo - pad_y).floor() as i32).clamp(0, h - 1)) as usize
            >> crate::terrain::CHUNK_SHIFT)
            .min(ch_h - 1);
        let ch_y1 = ((((y_hi + pad_y).floor() as i32).clamp(0, h - 1)) as usize
            >> crate::terrain::CHUNK_SHIFT)
            .min(ch_h - 1);

        let mut check_ground = false;
        let mut check_obs = false;
        for chy in ch_y0..=ch_y1 {
            let ch_row = chy * cw;
            for chx in ch_x0..=ch_x1 {
                let ch = ch_row + chx;
                if need_ground && cache.chunk_max_ground[ch] > seg_min_z + EPS {
                    check_ground = true;
                }
                if need_obstacles
                    && cache.chunk_has_obstacle[ch]
                    && cache.chunk_max_obstacle_top[ch] >= seg_min_z - EPS
                {
                    check_obs = true;
                }
            }
        }

        if check_ground {
            if !rays.test(t0, ground_height(m, point(a, b, t0)), false) {
                return rays.unblocked;
            }
            let mut gx = Lines::new(
                x_lo.floor().max(0.0) as i64,
                x_hi.ceil().min(m.width as f64) as i64,
                a.x,
                dx,
            );
            let mut gy = Lines::new(
                y_lo.floor().max(0.0) as i64,
                y_hi.ceil().min(m.height as f64) as i64,
                a.y,
                dy,
            );
            let d0 = x_a - y_a;
            let d1 = x_b - y_b;
            let mut gd = Lines::new(
                d0.min(d1).floor() as i64,
                d0.max(d1).ceil() as i64,
                a.x - a.y,
                dx - dy,
            );
            for lines in [&mut gx, &mut gy, &mut gd] {
                while let Some(u) = lines.peek() {
                    lines.bump();
                    if u > t0 + EPS
                        && u < t1 - EPS
                        && !rays.test(u, ground_height(m, point(a, b, u)), false)
                    {
                        return rays.unblocked;
                    }
                }
            }
            if !rays.test(t1, ground_height(m, point(a, b, t1)), false) {
                return rays.unblocked;
            }
        }

        if check_obs {
            let cx0 = ((x_lo - pad_x).floor() as i32).clamp(0, w - 1) as usize;
            let cx1 = ((x_hi + pad_x).floor() as i32).clamp(0, w - 1) as usize;
            let cy0 = ((y_lo - pad_y).floor() as i32).clamp(0, h - 1) as usize;
            let cy1 = ((y_hi + pad_y).floor() as i32).clamp(0, h - 1) as usize;
            let steep_y = dy.abs() > EPS;
            for cy in cy0..=cy1 {
                let fy = cy as f64;
                // Clip [t0, t1] to this cell row [fy - pad_y, fy + 1 + pad_y] so diagonal rays
                // only test cells along the ray rather than the full 8×8 chunk bounding box.
                let (r_cx0, r_cx1) = if steep_y {
                    let ya = (fy - pad_y - a.y) / dy;
                    let yb = (fy + 1.0 + pad_y - a.y) / dy;
                    let ta = ya.min(yb).max(t0);
                    let tb = ya.max(yb).min(t1);
                    if ta > tb {
                        continue;
                    }
                    let rx0 = a.x + dx * ta;
                    let rx1 = a.x + dx * tb;
                    let lo_x = (((rx0.min(rx1) - pad_x).floor() as i32)
                        .clamp(cx0 as i32, cx1 as i32)) as usize;
                    let hi_x = (((rx0.max(rx1) + pad_x).floor() as i32)
                        .clamp(cx0 as i32, cx1 as i32)) as usize;
                    (lo_x, hi_x)
                } else {
                    (cx0, cx1)
                };
                let row = cy * cache.width;
                for cx in r_cx0..=r_cx1 {
                    let cell = row + cx;
                    if !cache.occupied[cell] {
                        continue;
                    }
                    let fx = cx as f64;
                    let Some((lo, hi)) = rect_interval(a, b, fx, fy, fx + 1.0, fy + 1.0) else {
                        continue;
                    };
                    let oh = cache.obstacle_height[cell];
                    if cache.is_flat {
                        let top = cache.flat_elevation + oh;
                        if !rays.test(lo, top, true) {
                            return rays.unblocked;
                        }
                        if hi > lo && !rays.test(hi, top, true) {
                            return rays.unblocked;
                        }
                    } else {
                        if !rays.test(lo, ground_height(m, point(a, b, lo)) + oh, true) {
                            return rays.unblocked;
                        }
                        if hi > lo {
                            if (dx - dy).abs() > EPS {
                                let td = ((fx - fy) - (a.x - a.y)) / (dx - dy);
                                if td > lo
                                    && td < hi
                                    && !rays.test(td, ground_height(m, point(a, b, td)) + oh, true)
                                {
                                    return rays.unblocked;
                                }
                            }
                            if !rays.test(hi, ground_height(m, point(a, b, hi)) + oh, true) {
                                return rays.unblocked;
                            }
                        }
                    }
                }
            }
        }

        if t1 >= 1.0 - EPS {
            break;
        }
        t0 = t1;
    }

    rays.unblocked
}

pub(crate) fn visible_t(t: Terrain<'_>, a: Point, b: Point, ah: f64, bh: f64) -> bool {
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    eval_rays_chunked_t(t, a, b, [ga + ah], [gb + bh], RayExit::FirstBlocked)[0]
}

/// True when any ray from `a` at height `ah` to `b` at any of `bh[0..3]` is clear of terrain/obstacles.
pub(crate) fn any_target_ray_clear_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    ah: f64,
    bh: [f64; 3],
) -> bool {
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + ah; 3],
        [gb + bh[0], gb + bh[1], gb + bh[2]],
        RayExit::Exhausted,
    );
    open.into_iter().any(|ok| ok)
}

pub(crate) fn clear_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: &UnitSpec,
    target: &UnitSpec,
) -> bool {
    visible_t(t, a, b, observer.eye_height, target.eye_height)
}

pub(crate) fn shot_fraction_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: &UnitSpec,
    target: &UnitSpec,
) -> f64 {
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let th = target.target_heights;
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + shooter.muzzle_height; 3],
        [gb + th[0], gb + th[1], gb + th[2]],
        RayExit::Exhausted,
    );
    open.into_iter().filter(|ok| *ok).count() as f64 / 3.0
}
