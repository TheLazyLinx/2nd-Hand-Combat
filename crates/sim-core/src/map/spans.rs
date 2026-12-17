//! Chunk spans of a ray walk (`ray_walk.rs`): where one 8×8 terrain chunk span of `a`→`b` ends
//! and the next begins, enumerated forward or backward over the very same boundaries.
//!
//! Invariant: `prev_span_start` yields exactly `next_span_end`'s boundaries in reverse order.

use super::*;

/// The coarse 8×8 chunk grid line crossings of `a`→`b`, in increasing parametric order.
pub(super) fn chunk_lines(a: Point, b: Point, cw: usize, ch_h: usize) -> (Lines, Lines) {
    let cs = crate::terrain::CHUNK_SIZE as f64;
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    (
        Lines::new(
            (a.x.min(b.x) / cs).floor().max(0.0) as i64,
            (a.x.max(b.x) / cs).ceil().min(cw as f64) as i64,
            a.x / cs,
            dx / cs,
        ),
        Lines::new(
            (a.y.min(b.y) / cs).floor().max(0.0) as i64,
            (a.y.max(b.y) / cs).ceil().min(ch_h as f64) as i64,
            a.y / cs,
            dy / cs,
        ),
    )
}

/// The larger next crossing of two downward line walks, taken.
#[inline(always)]
fn pop_larger(cx_lines: &mut Lines, cy_lines: &mut Lines) -> Option<f64> {
    match (cx_lines.peek(), cy_lines.peek()) {
        (Some(x), Some(y)) if x >= y => {
            cx_lines.bump();
            Some(x)
        }
        (_, Some(y)) => {
            cy_lines.bump();
            Some(y)
        }
        (Some(x), None) => {
            cx_lines.bump();
            Some(x)
        }
        (None, None) => None,
    }
}

/// Walking reversed chunk lines downward, the start of the span ending where the last call
/// stopped (`1` at first): the forward walk's span boundaries in reverse. Forward, a crossing
/// ends a span unless it is at or past `1 - EPS` (the end), or within `EPS` past the span's start
/// (`0`, or the previous crossing kept). Crossings of one family lie a whole chunk apart, so only
/// an x and a y crossing can fall within `EPS` of each other, and forward keeps the earlier.
#[inline(always)]
pub(super) fn prev_span_start(cx_lines: &mut Lines, cy_lines: &mut Lines) -> f64 {
    loop {
        let Some(c) = pop_larger(cx_lines, cy_lines) else {
            return 0.0;
        };
        if c >= 1.0 - EPS {
            continue;
        }
        if c <= 0.0 + EPS {
            return 0.0;
        }
        let lower = cx_lines
            .peek()
            .into_iter()
            .chain(cy_lines.peek())
            .fold(f64::NEG_INFINITY, f64::max);
        if lower > 0.0 + EPS && c <= lower + EPS {
            continue;
        }
        return c;
    }
}

/// The end of the chunk span starting at `t0`: the next chunk-line crossing past `t0 + EPS`,
/// else the segment's end.
#[inline(always)]
pub(super) fn next_span_end(cx_lines: &mut Lines, cy_lines: &mut Lines, t0: f64) -> f64 {
    loop {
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
            (None, None) => return 1.0,
        };
        if next >= 1.0 - EPS {
            return 1.0;
        }
        if next > t0 + EPS {
            return next;
        }
    }
}
