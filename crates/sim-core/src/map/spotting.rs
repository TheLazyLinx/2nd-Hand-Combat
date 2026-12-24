//! Vegetation spotting cost along a sight line and detection of one unit by another
//! (conspicuity, reveal, and spotting range).

use super::*;

pub(crate) fn spotting_cost_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: Body,
    target: Body,
) -> f64 {
    spotting_cost_to_height_t(t, a, b, observer, target.eye_height())
}

/// `spotting_cost_t` to a point `height` metres above the ground at `b`.
pub(crate) fn spotting_cost_to_height_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: Body,
    height: f64,
) -> f64 {
    spotting_cost_chunked_t(t, a, b, observer.eye_height(), height, f64::INFINITY)
}

/// Coarse-chunk-accelerated spotting cost along `a -> b`, skipping vegetation-free 8×8 chunks in
/// O(1) and returning early once accumulated cost exceeds `max_cost`.
pub(super) fn spotting_cost_chunked_t(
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

/// Whether an observer at `a` detects a target at `b`: in range, eye-to-eye line clear, and
/// vegetation spotting cost within budget (or `revealed` / within 2 m). `observer_range` is his
/// range against a conspicuity-1.0 target: `Unit::spotting_range`, his posture's naked eye or his
/// binoculars while they are up (ADR 0028), or `Body::spotting_range` where no unit is involved.
///
/// `#[inline(always)]` (measured with `bench:rust:check`): perception's hot loop calls this once
/// per observer-target pair, and both perception stages run about twice as slow whenever it is not
/// inlined there (0.25 vs 0.11 ms a step on 384x256-open-protected, 11 December 2026). A plain
/// `#[inline]` left that to LLVM's heuristics, which unrelated edits flipped: ADR 0028's sight
/// changes alone took the 1914 benchmarks' perception from 0.78 to 1.56 ms (12 December 2026).
#[inline(always)]
pub(crate) fn detectable_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer: Body,
    observer_range: f64,
    target: Body,
    revealed: bool,
) -> bool {
    let distance = a.distance(b);
    // Conspicuity scales the observer's budget against this target (`* 1.0` for legacy).
    let spotting_range = observer_range * target.conspicuity();
    if distance > spotting_range {
        return false;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    if !eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + observer.eye_height()],
        [gb + target.eye_height()],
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
            observer.eye_height(),
            target.eye_height(),
            spotting_range + EPS,
        ) <= spotting_range + EPS
}
