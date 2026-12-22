//! How exposed a point is to observers, and the aim height a shooter picks over cover.

use super::*;

/// Detection multiplied by target exposure, sharing coarse-chunk traversal for all four rays.
/// Matches `if detectable_t(t, a, b, shooter, shooter.spotting_range(), target, revealed) { shot_fraction_t(t, a, b, shooter, target) } else { 0.0 }`.
pub(crate) fn exposure_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
    revealed: bool,
) -> f64 {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range() * target.conspicuity();
    if distance > spotting_range {
        return 0.0;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let eye_a = shooter.eye_height();
    let eye_b = target.eye_height();
    let muzzle = shooter.muzzle_height();
    let th = target.target_heights();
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
    shooter: Body,
    target: Body,
    revealed: bool,
) -> bool {
    exposed_walk(t, a, b, shooter, target, revealed, false)
}

/// Share of `target`'s body, standing at `b`, that an observer whose eyes are at `observer_eye`
/// above the ground at `a` can see past walls and the ground: the clear body samples out of three.
/// Vegetation is not counted (`spotting_cost_t`).
pub(crate) fn body_in_view_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    observer_eye: f64,
    target: Body,
) -> f64 {
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let open = eval_rays_chunked_t(
        t,
        a,
        b,
        [ga + observer_eye; 3],
        target.target_heights().map(|h| gb + h),
        RayExit::Exhausted,
    );
    open.into_iter().filter(|ok| *ok).count() as f64 / 3.0
}

/// `exposed_t`, testing the cover nearest `b` first: the same verdict, found sooner when what
/// hides `b` lies close to it, as when a wide search asks from thousands of cells whether an enemy
/// gone to ground behind his own crest can be seen.
pub(crate) fn exposed_far_end_first_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
    revealed: bool,
) -> bool {
    exposed_walk(t, a, b, shooter, target, revealed, true)
}

fn exposed_walk(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
    revealed: bool,
    far_end_first: bool,
) -> bool {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range() * target.conspicuity();
    if distance > spotting_range {
        return false;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let top = target
        .target_heights()
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let ray_a = [ga + shooter.eye_height(), ga + shooter.muzzle_height()];
    let ray_b = [gb + target.eye_height(), gb + top];
    let open = if far_end_first {
        eval_rays_far_end_first_t(t, a, b, ray_a, ray_b, RayExit::FirstOrRestBlocked)
    } else {
        eval_rays_chunked_t(t, a, b, ray_a, ray_b, RayExit::FirstOrRestBlocked)
    };
    if !(open[0] && open[1]) {
        return false;
    }
    revealed
        || distance <= 2.0
        || spotting_cost_chunked_t(
            t,
            a,
            b,
            shooter.eye_height(),
            target.eye_height(),
            spotting_range + EPS,
        ) <= spotting_range + EPS
}

/// Returns the vertical centre (above target ground) of the target's currently visible body sample
/// span when the target is both detectable and has at least one unblocked shot sample height.
pub(crate) fn shot_aim_height_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
    revealed: bool,
) -> Option<f64> {
    shot_aim_t(t, a, b, shooter, target, revealed).map(|(h, _)| h)
}

/// `shot_aim_height_t` with the exposed share of the target's body: the open body samples out of
/// three (aiming time, ADR 0026 §1, reuses these rays).
pub(crate) fn shot_aim_t(
    t: Terrain<'_>,
    a: Point,
    b: Point,
    shooter: Body,
    target: Body,
    revealed: bool,
) -> Option<(f64, f64)> {
    let distance = a.distance(b);
    let spotting_range = shooter.spotting_range() * target.conspicuity();
    if distance > spotting_range {
        return None;
    }
    let ga = t.cache.ground_height(t.map, a);
    let gb = t.cache.ground_height(t.map, b);
    let eye_a = shooter.eye_height();
    let eye_b = target.eye_height();
    let muzzle = shooter.muzzle_height();
    let th = target.target_heights();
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
    let mut open_samples = 0u32;
    for (idx, &ok) in open[1..].iter().enumerate() {
        if ok {
            let h = th[idx];
            min_h = min_h.min(h);
            max_h = max_h.max(h);
            open_samples += 1;
        }
    }
    let exposed = f64::from(open_samples) / th.len() as f64;
    min_h
        .is_finite()
        .then_some((0.5 * (min_h + max_h), exposed))
}
