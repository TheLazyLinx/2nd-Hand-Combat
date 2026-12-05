//! Terrain geometry queries: bounds, grid-cached obstacle checks, unified ray visibility/exposure,
//! vegetation spotting cost, swept-radius clearance, travel time, and single-pass advancement.
//!
//! Invariant: all `*_t` queries backed by `TerrainCache` match the reference oracles in `oracles.rs`
//! (solid obstacles block at `>=`, ground blocks at `>`, corner grazing blocks both directions).

use crate::{
    definitions::{surface_definition, UnitSpec},
    terrain::Terrain,
    types::*,
};

#[cfg(test)]
use crate::terrain::TerrainCache;

pub(crate) const UNIT_RADIUS: f64 = 0.25;
pub(crate) const EPS: f64 = 1e-9;

/// Inline break-point capacity: covers sight lines of a few hundred metres (a 300 m ray crosses
/// about 600 grid, row, and diagonal lines) without touching the heap (ADR 0016 §7).
const CUTS_INLINE: usize = 1024;

/// Stack-backed sorted break points along a segment; avoids heap allocation for normal ray lengths.
pub(crate) struct Cuts {
    inline: [f64; CUTS_INLINE],
    len: usize,
    overflow: Vec<f64>,
}

impl Cuts {
    #[inline]
    fn empty() -> Self {
        Self {
            inline: [0.0; CUTS_INLINE],
            len: 0,
            overflow: Vec::new(),
        }
    }

    #[inline]
    fn push(&mut self, value: f64) {
        if self.overflow.is_empty() {
            if self.len < self.inline.len() {
                self.inline[self.len] = value;
                self.len += 1;
            } else {
                self.overflow.reserve(self.inline.len() * 2);
                self.overflow.extend_from_slice(&self.inline[..self.len]);
                self.overflow.push(value);
            }
        } else {
            self.overflow.push(value);
        }
    }

    /// Removes near-duplicates (within `EPS`) from an ascending sequence, keeping the first.
    fn dedup_sorted(&mut self) {
        if self.overflow.is_empty() {
            let slice = &mut self.inline[..self.len];
            if self.len > 1 {
                let mut write = 1usize;
                for read in 1..self.len {
                    if (slice[read] - slice[write - 1]).abs() >= EPS {
                        slice[write] = slice[read];
                        write += 1;
                    }
                }
                self.len = write;
            }
        } else {
            self.overflow.dedup_by(|a, b| (*a - *b).abs() < EPS);
        }
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[f64] {
        if self.overflow.is_empty() {
            &self.inline[..self.len]
        } else {
            self.overflow.as_slice()
        }
    }
}

#[inline]
pub(crate) fn point(a: Point, b: Point, t: f64) -> Point {
    Point {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

pub(crate) fn inside(m: &ArenaMap, p: Point) -> bool {
    p.x.is_finite()
        && p.y.is_finite()
        && p.x >= UNIT_RADIUS
        && p.y >= UNIT_RADIUS
        && p.x <= m.width as f64 - UNIT_RADIUS
        && p.y <= m.height as f64 - UNIT_RADIUS
}

pub(crate) fn blocked_t(t: Terrain<'_>, p: Point) -> bool {
    if !inside(t.map, p) {
        return true;
    }
    if !t.cache.has_obstacles {
        return false;
    }
    let w = t.cache.width as i32;
    let h = t.cache.height as i32;
    let x0 = ((p.x - UNIT_RADIUS - EPS).floor() as i32).max(0);
    let x1 = ((p.x + UNIT_RADIUS + EPS).floor() as i32).min(w - 1);
    let y0 = ((p.y - UNIT_RADIUS - EPS).floor() as i32).max(0);
    let y1 = ((p.y + UNIT_RADIUS + EPS).floor() as i32).min(h - 1);
    let limit = UNIT_RADIUS * UNIT_RADIUS - EPS;
    for cy in y0..=y1 {
        let row = cy as usize * t.cache.width;
        let fy = cy as f64;
        let dy = p.y - p.y.clamp(fy, fy + 1.0);
        let dy2 = dy * dy;
        for cx in x0..=x1 {
            if t.cache.occupied[row + cx as usize] {
                let fx = cx as f64;
                let dx = p.x - p.x.clamp(fx, fx + 1.0);
                if dx * dx + dy2 < limit {
                    return true;
                }
            }
        }
    }
    false
}

#[inline]
pub(crate) fn surface(m: &ArenaMap, p: Point) -> Surface {
    let x = (p.x.floor() as usize).min(m.width as usize - 1);
    let y = (p.y.floor() as usize).min(m.height as usize - 1);
    m.surfaces[y * m.width as usize + x]
}

#[inline]
pub(crate) fn ground_height(m: &ArenaMap, p: Point) -> f64 {
    let x = (p.x.floor() as usize).min(m.width as usize - 1);
    let y = (p.y.floor() as usize).min(m.height as usize - 1);
    let u = p.x - x as f64;
    let v = p.y - y as f64;
    let w = m.width as usize + 1;
    let a = m.elevations[y * w + x];
    let b = m.elevations[y * w + x + 1];
    let c = m.elevations[(y + 1) * w + x];
    let d = m.elevations[(y + 1) * w + x + 1];
    if u >= v {
        a + (b - a) * u + (d - b) * v
    } else {
        a + (d - c) * u + (c - a) * v
    }
}

/// One family of grid lines (`x = k`, `y = k`, or `x - y = k`) crossed by a segment, yielding
/// their parameters `t = (k - origin) * inv` in ascending order.
struct Lines {
    next: i64,
    last: i64,
    step: i64,
    origin: f64,
    inv: f64,
}

impl Lines {
    /// Lines `lo..=hi` when the segment's delta along this family exceeds `EPS`, else none.
    fn new(lo: i64, hi: i64, origin: f64, delta: f64) -> Self {
        if delta.abs() <= EPS {
            return Self {
                next: 1,
                last: 0,
                step: 1,
                origin,
                inv: 0.0,
            };
        }
        let inv = 1.0 / delta;
        // `(k - origin) * inv` is monotone in `k`: ascending for `inv > 0`, so walk upward.
        let (next, last, step) = if inv > 0.0 { (lo, hi, 1) } else { (hi, lo, -1) };
        Self {
            next,
            last,
            step,
            origin,
            inv,
        }
    }

    #[inline]
    fn peek(&self) -> Option<f64> {
        let done = if self.step > 0 {
            self.next > self.last
        } else {
            self.next < self.last
        };
        if done {
            None
        } else {
            Some((self.next as f64 - self.origin) * self.inv)
        }
    }

    #[inline]
    fn bump(&mut self) {
        self.next += self.step;
    }
}

// Split at every grid line and diagonal: ground and surface are linear/constant in each interval.
// The three families are already ordered along the segment, so a three-way merge yields the
// sorted cut list directly (identical to sorting all cuts; ADR 0016 §7 amendment).
pub(crate) fn breaks(m: &ArenaMap, a: Point, b: Point) -> Cuts {
    let mut ts = Cuts::empty();
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut x_lines = Lines::new(
        a.x.min(b.x).floor().max(0.0) as u32 as i64,
        a.x.max(b.x).ceil().min(m.width as f64) as u32 as i64,
        a.x,
        dx,
    );
    let mut y_lines = Lines::new(
        a.y.min(b.y).floor().max(0.0) as u32 as i64,
        a.y.max(b.y).ceil().min(m.height as f64) as u32 as i64,
        a.y,
        dy,
    );
    let mut diagonals = Lines::new(
        (a.x - a.y).min(b.x - b.y).floor() as i32 as i64,
        (a.x - a.y).max(b.x - b.y).ceil() as i32 as i64,
        a.x - a.y,
        dx - dy,
    );
    ts.push(0.0);
    loop {
        let (tx, ty, td) = (x_lines.peek(), y_lines.peek(), diagonals.peek());
        let mut best = f64::INFINITY;
        let mut family = 3;
        for (i, t) in [tx, ty, td].into_iter().enumerate() {
            if let Some(t) = t {
                if t < best {
                    best = t;
                    family = i;
                }
            }
        }
        match family {
            0 => x_lines.bump(),
            1 => y_lines.bump(),
            2 => diagonals.bump(),
            _ => break,
        }
        if best >= 1.0 - EPS {
            // Every remaining cut in this family lies past the segment end.
            match family {
                0 => x_lines.next = x_lines.last + x_lines.step,
                1 => y_lines.next = y_lines.last + y_lines.step,
                _ => diagonals.next = diagonals.last + diagonals.step,
            }
            continue;
        }
        if best > EPS {
            ts.push(best);
        }
    }
    ts.push(1.0);
    ts.dedup_sorted();
    ts
}

#[inline]
pub(crate) fn rect_interval(
    a: Point,
    b: Point,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (v, d, min, max) in [(a.x, b.x - a.x, x0, x1), (a.y, b.y - a.y, y0, y1)] {
        if d.abs() < EPS {
            if v < min || v > max {
                return None;
            }
        } else {
            let t = (min - v) / d;
            let u = (max - v) / d;
            lo = lo.max(t.min(u));
            hi = hi.min(t.max(u));
            if lo > hi {
                return None;
            }
        }
    }
    Some((lo, hi))
}

/// When `eval_rays_chunked_t` may stop walking a ray batch before its end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RayExit {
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
fn eval_rays_chunked_t<const N: usize>(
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

pub(crate) fn spotting_cost_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: &UnitSpec,
    target: &UnitSpec,
) -> f64 {
    spotting_cost_chunked_t(
        t,
        a,
        b,
        observer.eye_height,
        target.eye_height,
        f64::INFINITY,
    )
}

/// Coarse-chunk-accelerated spotting cost along `a -> b`, skipping vegetation-free 8×8 chunks in
/// O(1) and returning early once accumulated cost exceeds `max_cost`.
fn spotting_cost_chunked_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer_eye: f64,
    target_eye: f64,
    max_cost: f64,
) -> f64 {
    let len = a.distance(b);
    if len <= EPS || !t.cache.has_vegetation {
        return len;
    }
    let cache = t.cache;
    let cw = cache.chunk_width;
    let ch_h = cache.chunk_height;
    let cs = crate::terrain::CHUNK_SIZE as f64;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let ga = cache.ground_height(t.map, a);
    let gb = cache.ground_height(t.map, b);
    let za = ga + observer_eye;
    let zb = gb + target_eye;
    let is_flat_ray = cache.is_flat && (observer_eye - target_eye).abs() < EPS;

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

    let mut cost = 0.0;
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

        let mid = 0.5 * (t0 + t1);
        let mp = point(a, b, mid);
        let chx = ((mp.x.floor() as usize).min(cache.width - 1)) >> crate::terrain::CHUNK_SHIFT;
        let chy = ((mp.y.floor() as usize).min(cache.height - 1)) >> crate::terrain::CHUNK_SHIFT;
        if let Some(def) = cache.chunk_uniform_surface[chy * cw + chx] {
            if def.veg_height <= 0.0 {
                cost += len * (t1 - t0);
                if cost > max_cost {
                    return cost;
                }
                if t1 >= 1.0 - EPS {
                    break;
                }
                t0 = t1;
                continue;
            }
            if is_flat_ray {
                let mult = if def.veg_height >= observer_eye {
                    def.spot_mult
                } else {
                    1.0
                };
                cost += len * (t1 - t0) * mult;
                if cost > max_cost {
                    return cost;
                }
                if t1 >= 1.0 - EPS {
                    break;
                }
                t0 = t1;
                continue;
            }
            if cache.is_flat {
                let dd0 = cache.flat_elevation + def.veg_height - (za + (zb - za) * t0);
                let dd1 = cache.flat_elevation + def.veg_height - (za + (zb - za) * t1);
                let fraction = if dd0 >= 0.0 && dd1 >= 0.0 {
                    1.0
                } else if dd0 < 0.0 && dd1 < 0.0 {
                    0.0
                } else {
                    let crossing = dd0 / (dd0 - dd1);
                    if dd0 >= 0.0 {
                        crossing
                    } else {
                        1.0 - crossing
                    }
                };
                cost += len * (t1 - t0) * (1.0 + (def.spot_mult - 1.0) * fraction);
                if cost > max_cost {
                    return cost;
                }
                if t1 >= 1.0 - EPS {
                    break;
                }
                t0 = t1;
                continue;
            }
        }
        {
            // Walk cell (and, when needed, diagonal) cuts strictly inside [t0, t1].
            let x_a = a.x + dx * t0;
            let x_b = a.x + dx * t1;
            let y_a = a.y + dy * t0;
            let y_b = a.y + dy * t1;
            let mut gx = Lines::new(
                x_a.min(x_b).floor().max(0.0) as i64,
                x_a.max(x_b).ceil().min(t.map.width as f64) as i64,
                a.x,
                dx,
            );
            let mut gy = Lines::new(
                y_a.min(y_b).floor().max(0.0) as i64,
                y_a.max(y_b).ceil().min(t.map.height as f64) as i64,
                a.y,
                dy,
            );
            let d0 = x_a - y_a;
            let d1 = x_b - y_b;
            let mut gd = if is_flat_ray {
                Lines::new(1, 0, 0.0, 0.0)
            } else {
                Lines::new(
                    d0.min(d1).floor() as i64,
                    d0.max(d1).ceil() as i64,
                    a.x - a.y,
                    dx - dy,
                )
            };
            let mut u0 = t0;
            loop {
                let u1 = loop {
                    let (tx, ty, td) = (gx.peek(), gy.peek(), gd.peek());
                    let mut best = f64::INFINITY;
                    let mut family = 3;
                    for (i, cand) in [tx, ty, td].into_iter().enumerate() {
                        if let Some(v) = cand {
                            if v < best {
                                best = v;
                                family = i;
                            }
                        }
                    }
                    match family {
                        0 => gx.bump(),
                        1 => gy.bump(),
                        2 => gd.bump(),
                        _ => break t1,
                    }
                    if best >= t1 - EPS {
                        break t1;
                    }
                    if best > u0 + EPS {
                        break best;
                    }
                };
                let smid = 0.5 * (u0 + u1);
                let def = cache.cell_surface(point(a, b, smid));
                let mut fraction = 0.0;
                if def.veg_height > 0.0 {
                    if is_flat_ray {
                        fraction = if def.veg_height >= observer_eye {
                            1.0
                        } else {
                            0.0
                        };
                    } else {
                        let delta = |u: f64| {
                            cache.ground_height(t.map, point(a, b, u)) + def.veg_height
                                - (za + (zb - za) * u)
                        };
                        let dd0 = delta(u0);
                        let dd1 = delta(u1);
                        fraction = if dd0 >= 0.0 && dd1 >= 0.0 {
                            1.0
                        } else if dd0 < 0.0 && dd1 < 0.0 {
                            0.0
                        } else {
                            let crossing = dd0 / (dd0 - dd1);
                            if dd0 >= 0.0 {
                                crossing
                            } else {
                                1.0 - crossing
                            }
                        };
                    }
                }
                cost += len * (u1 - u0) * (1.0 + (def.spot_mult - 1.0) * fraction);
                if cost > max_cost {
                    return cost;
                }
                if u1 >= t1 - EPS {
                    break;
                }
                u0 = u1;
            }
        }

        if t1 >= 1.0 - EPS {
            break;
        }
        t0 = t1;
    }
    cost
}

pub(crate) fn detectable_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: &UnitSpec,
    target: &UnitSpec,
    revealed: bool,
) -> bool {
    let distance = a.distance(b);
    // Conspicuity scales the observer's budget against this target (`* 1.0` for legacy).
    let spotting_range = observer.spotting_range * target.conspicuity;
    if distance > spotting_range {
        return false;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    if !eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + observer.eye_height],
        [gb + target.eye_height],
        RayExit::FirstBlocked,
    )[0]
    {
        return false;
    }
    revealed
        || distance <= 2.0
        || spotting_cost_chunked_t(
            t,
            a,
            b,
            observer.eye_height,
            target.eye_height,
            spotting_range + EPS,
        ) <= spotting_range + EPS
}

/// Detection multiplied by target exposure, sharing coarse-chunk traversal for all four rays.
/// Matches `if detectable_t(t, a, b, shooter, target, revealed) { shot_fraction_t(t, a, b, shooter, target) } else { 0.0 }`.
pub(crate) fn exposure_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: &UnitSpec,
    target: &UnitSpec,
    revealed: bool,
) -> f64 {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range * target.conspicuity;
    if distance > spotting_range {
        return 0.0;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let eye_a = shooter.eye_height;
    let eye_b = target.eye_height;
    let muzzle = shooter.muzzle_height;
    let th = target.target_heights;
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + eye_a, ga + muzzle, ga + muzzle, ga + muzzle],
        [gb + eye_b, gb + th[0], gb + th[1], gb + th[2]],
        RayExit::FirstOrRestBlocked,
    );
    // Body rays first: with no body sample open the exposure is zero whatever the sight line.
    let body_open = open[1..].iter().filter(|ok| **ok).count();
    if body_open == 0 || !open[0] {
        return 0.0;
    }
    if !revealed
        && distance > 2.0
        && spotting_cost_chunked_t(t, a, b, eye_a, eye_b, spotting_range + EPS)
            > spotting_range + EPS
    {
        return 0.0;
    }
    body_open as f64 / 3.0
}

/// `exposure_t(..) > 0.0` with two rays instead of four. Ground and obstacles block rays from
/// below (height fields), so from one origin a ray to a higher end point is clear wherever a lower
/// one is: some body sample is open exactly when the highest one is. Dropping the low body rays
/// also lets the chunk pass skip ground those rays would have sampled.
pub(crate) fn exposed_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: &UnitSpec,
    target: &UnitSpec,
    revealed: bool,
) -> bool {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range * target.conspicuity;
    if distance > spotting_range {
        return false;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let top = target
        .target_heights
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + shooter.eye_height, ga + shooter.muzzle_height],
        [gb + target.eye_height, gb + top],
        RayExit::FirstOrRestBlocked,
    );
    if !(open[0] && open[1]) {
        return false;
    }
    revealed
        || distance <= 2.0
        || spotting_cost_chunked_t(
            t,
            a,
            b,
            shooter.eye_height,
            target.eye_height,
            spotting_range + EPS,
        ) <= spotting_range + EPS
}

/// Returns the vertical centre (above target ground) of the target's currently visible body sample
/// span when the target is both detectable and has at least one unblocked shot sample height.
pub(crate) fn shot_aim_height_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: &UnitSpec,
    target: &UnitSpec,
    revealed: bool,
) -> Option<f64> {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range * target.conspicuity;
    if distance > spotting_range {
        return None;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let eye_a = shooter.eye_height;
    let eye_b = target.eye_height;
    let muzzle = shooter.muzzle_height;
    let th = target.target_heights;
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + eye_a, ga + muzzle, ga + muzzle, ga + muzzle],
        [gb + eye_b, gb + th[0], gb + th[1], gb + th[2]],
        RayExit::FirstOrRestBlocked,
    );
    // Body rays first: ray 0's flag is unresolved once every body sample is blocked.
    if !open[0] || !open[1..].iter().any(|ok| *ok) {
        return None;
    }
    if !revealed
        && distance > 2.0
        && spotting_cost_chunked_t(t, a, b, eye_a, eye_b, spotting_range + EPS)
            > spotting_range + EPS
    {
        return None;
    }
    let mut min_h = f64::INFINITY;
    let mut max_h = f64::NEG_INFINITY;
    for (idx, &ok) in open[1..].iter().enumerate() {
        if ok {
            let h = th[idx];
            min_h = min_h.min(h);
            max_h = max_h.max(h);
        }
    }
    min_h.is_finite().then_some(0.5 * (min_h + max_h))
}

#[inline]
fn slope_factor(grade: f64) -> f64 {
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
fn multiplier_t(t: Terrain<'_>, a: Point, b: Point) -> f64 {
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

fn multiplier(m: &ArenaMap, a: Point, b: Point) -> f64 {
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

#[cfg(test)]
pub(crate) fn movement_multiplier(m: &ArenaMap, a: Point, b: Point) -> f64 {
    multiplier(m, a, b)
}

#[inline]
fn segment_point_distance(a: Point, b: Point, p: Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l = dx * dx + dy * dy;
    let t = if l < EPS {
        0.0
    } else {
        ((p.x - a.x) * dx + (p.y - a.y) * dy) / l
    };
    point(a, b, t.clamp(0.0, 1.0)).distance(p)
}

#[inline]
fn cell_blocks_sweep(a: Point, b: Point, x: f64, y: f64) -> bool {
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

fn sweep_clear_t(t: Terrain<'_>, a: Point, b: Point) -> bool {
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

// Convenience wrappers for standalone tests that operate on a raw `&ArenaMap` with baseline infantry metrics.
#[cfg(test)]
pub(crate) fn blocked(m: &ArenaMap, p: Point) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    blocked_t(cache.view(m), p)
}
#[cfg(test)]
pub(crate) fn visible(m: &ArenaMap, a: Point, b: Point, ah: f64, bh: f64) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    visible_t(cache.view(m), a, b, ah, bh)
}
#[cfg(test)]
pub(crate) fn clear(m: &ArenaMap, a: Point, b: Point) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    clear_t(cache.view(m), a, b, unit, unit)
}
#[cfg(test)]
pub(crate) fn shot_fraction(m: &ArenaMap, a: Point, b: Point) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    shot_fraction_t(cache.view(m), a, b, unit, unit)
}
#[cfg(test)]
pub(crate) fn spotting_cost(m: &ArenaMap, a: Point, b: Point) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    spotting_cost_t(cache.view(m), a, b, unit, unit)
}
#[cfg(test)]
pub(crate) fn detectable(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    detectable_t(cache.view(m), a, b, unit, unit, revealed)
}
#[cfg(test)]
pub(crate) fn exposure(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> f64 {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    exposure_t(cache.view(m), a, b, unit, unit, revealed)
}
#[cfg(test)]
pub(crate) fn exposed(m: &ArenaMap, a: Point, b: Point, revealed: bool) -> bool {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    exposed_t(cache.view(m), a, b, unit, unit, revealed)
}
#[cfg(test)]
pub(crate) fn travel_time(m: &ArenaMap, a: Point, b: Point) -> Option<f64> {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    travel_time_t(cache.view(m), a, b, unit.speed)
}
#[cfg(test)]
pub(crate) fn advance_toward(m: &ArenaMap, a: Point, b: Point, budget: f64) -> (Point, f64) {
    let cache = TerrainCache::without_neighbors(m);
    let unit = crate::definitions::default_unit_spec();
    advance_toward_t(cache.view(m), a, b, budget, unit.speed)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let low = crate::definitions::default_unit_spec(); // eye_height = 1.6
        let tall = crate::definitions::unit_spec("test-scout").unwrap(); // eye_height = 2.2
                                                                         // Ray goes linearly from z=1.6 to z=2.2 across 6 m: crosses 1.8 m at 1/3 of the distance (2 m below canopy).
        let cost = spotting_cost_t(terrain, p(1.0, 1.5), p(7.0, 1.5), low, tall);
        let expected = 6.0 * (1.0 + (2.0 - 1.0) * (1.0 / 3.0));
        assert!(
            (cost - expected).abs() < 1e-8,
            "expected {expected}, got {cost}"
        );
    }
}
