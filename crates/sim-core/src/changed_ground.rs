//! Ground that shells changed, and which soldiers must think again because of it (ADR 0033).
//!
//! A shell changes a few metres of ground. A man elsewhere keeps his route and his sightings, and
//! decides at his usual time. Waking the whole map instead cost up to 130 ms in the tick after an
//! impact (#79).
//!
//! Invariant: shells lower walls and never raise them, so a route planned before an impact can
//! still be walked. A soldier whose route is affected follows it until his staggered replan tick.

use crate::{types::Point, unit::Unit};

/// The box of cells one shell changed, with the ring around it whose slopes changed too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ChangedGround {
    min: Point,
    max: Point,
    /// A wall came down, so there may now be a way where there was none.
    pub opened: bool,
}

impl ChangedGround {
    /// Cell (`x`, `y`) changed; `opened` when a wall there came down. The cells around it share
    /// its corners.
    pub(crate) fn cell(x: u32, y: u32, opened: bool) -> Self {
        let (x, y) = (f64::from(x), f64::from(y));
        Self {
            min: Point {
                x: x - 1.0,
                y: y - 1.0,
            },
            max: Point {
                x: x + 2.0,
                y: y + 2.0,
            },
            opened,
        }
    }

    /// The smallest box holding both.
    pub(crate) fn join(self, other: Self) -> Self {
        Self {
            min: Point {
                x: self.min.x.min(other.min.x),
                y: self.min.y.min(other.min.y),
            },
            max: Point {
                x: self.max.x.max(other.max.x),
                y: self.max.y.max(other.max.y),
            },
            opened: self.opened || other.opened,
        }
    }

    /// Whether the straight line from `a` to `b` touches this ground.
    pub(crate) fn crosses(&self, a: Point, b: Point) -> bool {
        let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
        for (from, to, min, max) in [
            (a.x, b.x, self.min.x, self.max.x),
            (a.y, b.y, self.min.y, self.max.y),
        ] {
            let run = to - from;
            if run == 0.0 {
                if from < min || from > max {
                    return false;
                }
                continue;
            }
            let (t0, t1) = ((min - from) / run, (max - from) / run);
            enter = enter.max(t0.min(t1));
            leave = leave.min(t0.max(t1));
        }
        enter <= leave
    }

    /// The same ground with `metres` more on every side.
    pub(crate) fn widened(&self, metres: f64) -> Self {
        let mut wide = *self;
        wide.min.x -= metres;
        wide.min.y -= metres;
        wide.max.x += metres;
        wide.max.y += metres;
        wide
    }
}

/// Marks each route the changed ground can alter, and has each soldier whose own spot or goal
/// changed decide on the next tick. Nobody else is woken: contacts that come or go across the
/// ground wake a man through his sightings.
pub(crate) fn wake(units: &mut [Unit], ground: &[ChangedGround]) {
    for u in units {
        let here = u.nav.position;
        for g in ground {
            u.nav.route.note_changed(here, g);
            u.needs_decision |=
                g.crosses(here, here) || u.nav.goal.is_some_and(|goal| g.crosses(goal, goal));
        }
    }
}

#[cfg(test)]
#[path = "changed_ground_tests.rs"]
mod tests;
