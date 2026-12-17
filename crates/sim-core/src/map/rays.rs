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
    ray_walk::walk_rays(t, a, b, ray_a, ray_b, exit, false)
}

/// `eval_rays_chunked_t` testing the chunk spans nearest `b` first (H6 performance gate): the
/// forward walk's own spans and sample points, taken from the far end, so a ray blocked by cover
/// just in front of a distant `b` stops there instead of crossing the whole field first. Whether
/// each ray is blocked somewhere is the same in either order (a skipped span could block no open
/// ray); after an early `exit` the unresolved flags may differ, as `RayExit` says.
pub(super) fn eval_rays_far_end_first_t<const N: usize>(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    ray_a: [f64; N],
    ray_b: [f64; N],
    exit: RayExit,
) -> [bool; N] {
    ray_walk::walk_rays(t, a, b, ray_a, ray_b, exit, true)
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

pub(crate) fn clear_t(t: Terrain<'_>, a: Point, b: Point, observer: Body, target: Body) -> bool {
    visible_t(t, a, b, observer.eye_height(), target.eye_height())
}

pub(crate) fn shot_fraction_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
) -> f64 {
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let th = target.target_heights();
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + shooter.muzzle_height(); 3],
        [gb + th[0], gb + th[1], gb + th[2]],
        RayExit::Exhausted,
    );
    open.into_iter().filter(|ok| *ok).count() as f64 / 3.0
}
