//! The chunked ray walk behind `rays.rs` (ADR 0012 §4, M4): a batch of rays from `a` to `b`
//! tested span by span over 8×8 terrain chunks, skipping empty or low chunks in O(1). The walk
//! runs forward, or from the far end (H6 performance gate) over the very same spans and sample
//! points, so the two find exactly the same rays blocked.
//!
//! Invariant: both directions test identical `(u, height)` samples; only their order differs.

use super::spans::{chunk_lines, next_span_end, prev_span_start};
use super::*;

/// The rays of one evaluation, with which are still unblocked.
pub(super) struct RayBatch<const N: usize> {
    ray_a: [f64; N],
    ray_b: [f64; N],
    exit: RayExit,
    unblocked: [bool; N],
    open_count: usize,
}

impl<const N: usize> RayBatch<N> {
    #[inline]
    pub(super) fn test(&mut self, u: f64, top: f64, solid: bool) -> bool {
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

/// What every chunk span of one segment's rays shares.
#[derive(Clone, Copy)]
struct ChunkWalk<'a, const N: usize> {
    cache: &'a crate::terrain::TerrainCache,
    m: &'a ArenaMap,
    a: Point,
    b: Point,
    dx: f64,
    dy: f64,
    pad_x: f64,
    pad_y: f64,
    w: i32,
    h: i32,
    cw: usize,
    ch_h: usize,
    need_ground: bool,
    need_obstacles: bool,
    ray_a: [f64; N],
    ray_b: [f64; N],
}

impl<const N: usize> ChunkWalk<'_, N> {
    /// Tests the still-open rays over span `[t0, t1]`; false once `rays` says to stop.
    #[inline(always)]
    fn span(&self, rays: &mut RayBatch<N>, t0: f64, t1: f64) -> bool {
        let Self {
            cache,
            m,
            a,
            b,
            dx,
            dy,
            pad_x,
            pad_y,
            w,
            h,
            cw,
            ch_h,
            need_ground,
            need_obstacles,
            ray_a,
            ray_b,
        } = *self;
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
                return false;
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
                        return false;
                    }
                }
            }
            if !rays.test(t1, ground_height(m, point(a, b, t1)), false) {
                return false;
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
                            return false;
                        }
                        if hi > lo && !rays.test(hi, top, true) {
                            return false;
                        }
                    } else {
                        if !rays.test(lo, ground_height(m, point(a, b, lo)) + oh, true) {
                            return false;
                        }
                        if hi > lo {
                            if (dx - dy).abs() > EPS {
                                let td = ((fx - fy) - (a.x - a.y)) / (dx - dy);
                                if td > lo
                                    && td < hi
                                    && !rays.test(td, ground_height(m, point(a, b, td)) + oh, true)
                                {
                                    return false;
                                }
                            }
                            if !rays.test(hi, ground_height(m, point(a, b, hi)) + oh, true) {
                                return false;
                            }
                        }
                    }
                }
            }
        }
        true
    }
}

/// Walks `a`→`b` in chunk spans, forward or from the far end (the same spans and samples either
/// way), testing each span's ground and obstacles against the still-open rays.
pub(super) fn walk_rays<const N: usize>(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    ray_a: [f64; N],
    ray_b: [f64; N],
    exit: RayExit,
    far_end_first: bool,
) -> [bool; N] {
    let cache = t.cache;
    let m = t.map;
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

    let cw = cache.chunk_width;
    let ch_h = cache.chunk_height;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let walk = ChunkWalk {
        cache,
        m,
        a,
        b,
        dx,
        dy,
        pad_x: EPS * dx.abs().max(1.0) * 4.0,
        pad_y: EPS * dy.abs().max(1.0) * 4.0,
        w: cache.width as i32,
        h: cache.height as i32,
        cw,
        ch_h,
        need_ground,
        need_obstacles,
        ray_a,
        ray_b,
    };

    let (mut cx_lines, mut cy_lines) = chunk_lines(a, b, cw, ch_h);

    if far_end_first {
        let (mut cx_lines, mut cy_lines) = (cx_lines.reversed(), cy_lines.reversed());
        let mut t1 = 1.0_f64;
        loop {
            let t0 = prev_span_start(&mut cx_lines, &mut cy_lines);
            if !walk.span(&mut rays, t0, t1) {
                return rays.unblocked;
            }
            if t0 == 0.0 {
                break;
            }
            t1 = t0;
        }
    } else {
        let mut t0 = 0.0_f64;
        loop {
            let t1 = next_span_end(&mut cx_lines, &mut cy_lines, t0);
            if !walk.span(&mut rays, t0, t1) {
                return rays.unblocked;
            }
            if t1 >= 1.0 - EPS {
                break;
            }
            t0 = t1;
        }
    }

    rays.unblocked
}
