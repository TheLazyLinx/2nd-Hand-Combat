//! Segment-to-cell geometry: the parametric cuts where a segment crosses cell boundaries and
//! obstacle rectangles, kept inline for short segments.

use super::*;

/// Inline break-point capacity: covers sight lines of a few hundred metres (a 300 m ray crosses
/// about 600 grid, row, and diagonal lines) without touching the heap (ADR 0016 §7).
pub(super) const CUTS_INLINE: usize = 1024;

/// Stack-backed sorted break points along a segment; avoids heap allocation for normal ray lengths.
pub(crate) struct Cuts {
    inline: [f64; CUTS_INLINE],
    len: usize,
    overflow: Vec<f64>,
}

impl Cuts {
    #[inline]
    pub(super) fn empty() -> Self {
        Self {
            inline: [0.0; CUTS_INLINE],
            len: 0,
            overflow: Vec::new(),
        }
    }

    #[inline]
    pub(super) fn push(&mut self, value: f64) {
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
    pub(super) fn dedup_sorted(&mut self) {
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

/// One family of grid lines (`x = k`, `y = k`, or `x - y = k`) crossed by a segment, yielding
/// their parameters `t = (k - origin) * inv` in ascending order.
pub(super) struct Lines {
    next: i64,
    last: i64,
    step: i64,
    origin: f64,
    inv: f64,
}

impl Lines {
    /// Lines `lo..=hi` when the segment's delta along this family exceeds `EPS`, else none.
    pub(super) fn new(lo: i64, hi: i64, origin: f64, delta: f64) -> Self {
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
    pub(super) fn peek(&self) -> Option<f64> {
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
    pub(super) fn bump(&mut self) {
        self.next += self.step;
    }

    /// The lines not yet taken, walked the other way: the same crossings, in reverse order.
    pub(super) fn reversed(self) -> Self {
        Self {
            next: self.last,
            last: self.next,
            step: -self.step,
            ..self
        }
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
