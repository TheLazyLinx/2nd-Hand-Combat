//! The far-end-first ray walk (`eval_rays_far_end_first_t`, `exposed_far_end_first_t`, H6
//! performance gate) gives the forward walk's verdicts: its chunk spans are the forward spans in
//! reverse, even through chunk corners; on every 1914 scenario map exhaustive batches block
//! exactly the same rays; and the exposure check agrees for every body and range.

use super::spans::{chunk_lines, next_span_end, prev_span_start};
use super::*;
use crate::{definitions::catalog, terrain::TerrainCache, unit::Body};

/// A small deterministic xorshift, so the pairs are the same on every run.
struct Pairs(u64);

impl Pairs {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// A point on `m`, and half the time a second within 60 m of the first (cover is close).
    fn pair(&mut self, m: &ArenaMap, k: usize) -> (Point, Point) {
        let (w, h) = (m.width as f64, m.height as f64);
        let a = Point {
            x: 0.3 + self.unit() * (w - 0.6),
            y: 0.3 + self.unit() * (h - 0.6),
        };
        let b = if k.is_multiple_of(2) {
            Point {
                x: 0.3 + self.unit() * (w - 0.6),
                y: 0.3 + self.unit() * (h - 0.6),
            }
        } else {
            Point {
                x: (a.x + self.unit() * 120.0 - 60.0).clamp(0.3, w - 0.3),
                y: (a.y + self.unit() * 120.0 - 60.0).clamp(0.3, h - 0.3),
            }
        };
        (a, b)
    }
}

/// The span boundaries of `a`→`b` on a 48×32-chunk map (384 × 256 m), forward and backward.
fn span_bounds(a: Point, b: Point) -> (Vec<f64>, Vec<f64>) {
    let (mut cx, mut cy) = chunk_lines(a, b, 48, 32);
    let mut forward = vec![0.0];
    let mut t0 = 0.0;
    loop {
        let t1 = next_span_end(&mut cx, &mut cy, t0);
        forward.push(t1);
        if t1 >= 1.0 - EPS {
            break;
        }
        t0 = t1;
    }
    let (cx, cy) = chunk_lines(a, b, 48, 32);
    let (mut cx, mut cy) = (cx.reversed(), cy.reversed());
    let mut backward = vec![1.0];
    loop {
        let t0 = prev_span_start(&mut cx, &mut cy);
        backward.push(t0);
        if t0 == 0.0 {
            break;
        }
    }
    backward.reverse();
    (forward, backward)
}

#[test]
fn backward_chunk_spans_are_the_forward_spans_reversed_even_through_corners() {
    let p = |x: f64, y: f64| Point { x, y };
    // Exactly through chunk corners, a hair beside them, along and onto chunk lines, from and to
    // chunk lines, and short segments inside one chunk.
    let mut cases = vec![
        (p(4.0, 4.0), p(100.0, 100.0)),
        (p(0.0, 0.0), p(256.0, 256.0)),
        (p(8.0, 8.0), p(200.0, 104.0)),
        (p(8.0 + 1e-10, 8.0), p(200.0, 104.0 - 1e-10)),
        (p(3.0, 16.0), p(300.0, 16.0)),
        (p(16.0, 3.0), p(16.0, 250.0)),
        (p(379.5, 250.5), p(0.5, 0.5)),
        (p(10.0, 10.0), p(12.0, 13.0)),
        (p(64.0, 40.0), p(16.0, 40.0)),
        (p(56.0, 24.0), p(24.0, 56.0)),
        (p(56.0, 24.0 + 5e-10), p(24.0, 56.0)),
    ];
    let mut pairs = Pairs(0x5a17_c0de_0123);
    let grid = ArenaMap::flat(384, 256);
    for k in 0..4000 {
        let (a, b) = pairs.pair(&grid, k);
        cases.push((a, b));
        // Snap some to the chunk grid so x and y crossings coincide or nearly do.
        let snap = |v: f64| (v / 8.0).round() * 8.0;
        cases.push((p(snap(a.x), snap(a.y)), p(snap(b.x), snap(b.y))));
        cases.push((
            p(snap(a.x) + 1e-10, snap(a.y)),
            p(snap(b.x), snap(b.y) - 3e-10),
        ));
    }
    for (a, b) in cases {
        let (forward, backward) = span_bounds(a, b);
        assert_eq!(backward, forward, "spans {a:?} -> {b:?}");
    }
}

#[test]
fn exhaustive_far_end_first_batches_block_the_same_rays_as_the_forward_walk() {
    let mut pairs = Pairs(0x4806_f17e_57a1);
    let (mut open, mut blocked) = (0, 0);
    for preset in &catalog().scenarios {
        let m = &preset.scenario.map;
        let cache = TerrainCache::new(m);
        let t = cache.view(m);
        for k in 0..1500 {
            let (a, b) = pairs.pair(m, k);
            let (ga, gb) = (cache.ground_height(m, a), cache.ground_height(m, b));
            // Eye and muzzle heights of standing, kneeling and prone soldiers.
            let ray_a = [ga + 1.6, ga + 1.4, ga + 0.4, ga + 0.2];
            let ray_b = [gb + 1.75, gb + 0.9, gb + 0.35, gb + 0.1];
            let forward = eval_rays_chunked_t(t, a, b, ray_a, ray_b, RayExit::Exhausted);
            let far_first = eval_rays_far_end_first_t(t, a, b, ray_a, ray_b, RayExit::Exhausted);
            assert_eq!(far_first, forward, "{} rays {a:?} -> {b:?}", preset.id);
            for ok in forward {
                if ok {
                    open += 1;
                } else {
                    blocked += 1;
                }
            }
        }
    }
    assert!(
        open > 1000 && blocked > 1000,
        "{open} open / {blocked} blocked"
    );
}

#[test]
fn far_end_first_exposure_agrees_with_exposed_t_for_every_body() {
    let ids = ["fr-infantry-1914", "de-infantry-1914", "de-mg-crew-1914"];
    let specs: Vec<_> = ids
        .iter()
        .map(|id| crate::definitions::unit_spec(id).expect("1914 unit spec"))
        .collect();
    let mut pairs = Pairs(0x91c3_0b2d_e5a7);
    let (mut seen, mut hidden) = (0, 0);
    for preset in &catalog().scenarios {
        let m = &preset.scenario.map;
        let cache = TerrainCache::new(m);
        let t = cache.view(m);
        for k in 0..1500 {
            let (a, b) = pairs.pair(m, k);
            let shooter = Body::upright(specs[k % specs.len()]);
            // Standing, crouched and nearly flat targets.
            let target = Body {
                spec: specs[(k / 3) % specs.len()],
                crouch: [0.0, 0.5, 1.3][k % 3],
            };
            for revealed in [false, true] {
                let expected = exposed_t(t, a, b, shooter, target, revealed);
                let far_first = exposed_far_end_first_t(t, a, b, shooter, target, revealed);
                assert_eq!(
                    far_first, expected,
                    "{} exposed {a:?} -> {b:?} (revealed {revealed})",
                    preset.id
                );
                if expected {
                    seen += 1;
                } else {
                    hidden += 1;
                }
            }
        }
    }
    assert!(seen > 500 && hidden > 500, "{seen} seen / {hidden} hidden");
}
