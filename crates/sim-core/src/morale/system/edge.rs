//! Faction retreat edges for routing and flight (ADR 0014 §6, amendment of 30 December 2026).
//!
//! Invariants: chosen once, at the start of each battle, a linked second one included. An edge
//! never leads toward the enemy's starting position or across it. No RNG.

use crate::{types::*, unit::Unit};

/// An edge leads away from the enemy when it lies within 60° of straight away from him; this is the
/// cosine of that angle. One edge always lies within 45°, and near a corner two may qualify.
const AWAY_COS: f64 = 0.5;

/// Map edge a faction routs toward, chosen once at battle start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    MinY,
    MaxY,
    MinX,
    MaxX,
}

impl Edge {
    const ORDER: [Edge; 4] = [Edge::MinY, Edge::MaxY, Edge::MinX, Edge::MaxX];

    #[inline]
    pub(crate) fn distance(self, map: &ArenaMap, p: Point) -> f64 {
        match self {
            Edge::MinY => p.y,
            Edge::MaxY => map.height as f64 - p.y,
            Edge::MinX => p.x,
            Edge::MaxX => map.width as f64 - p.x,
        }
    }

    /// The point `inset` metres inside this edge straight behind `p`.
    #[inline]
    pub(crate) fn point_behind(self, map: &ArenaMap, p: Point, inset: f64) -> Point {
        let (w, h) = (map.width as f64, map.height as f64);
        match self {
            Edge::MinY => Point { x: p.x, y: inset },
            Edge::MaxY => Point {
                x: p.x,
                y: h - inset,
            },
            Edge::MinX => Point { x: inset, y: p.y },
            Edge::MaxX => Point {
                x: w - inset,
                y: p.y,
            },
        }
    }

    #[inline]
    pub(crate) fn direction(self) -> (f64, f64) {
        match self {
            Edge::MinY => (0.0, -1.0),
            Edge::MaxY => (0.0, 1.0),
            Edge::MinX => (-1.0, 0.0),
            Edge::MaxX => (1.0, 0.0),
        }
    }
}

/// Mean starting position of the men whose faction is on `side`.
fn mean_start(units: &[Unit], side: impl Fn(u32) -> bool) -> Option<Point> {
    let (mut sum, mut n) = (Point { x: 0.0, y: 0.0 }, 0usize);
    for u in units.iter().filter(|u| side(u.placement.faction)) {
        sum.x += u.placement.position.x;
        sum.y += u.placement.position.y;
        n += 1;
    }
    let n = (n > 0).then_some(n as f64)?;
    Some(Point {
        x: sum.x / n,
        y: sum.y / n,
    })
}

/// The map edge nearest the faction's mean starting position among those that lead away from the
/// enemy's (ties: MinY, MaxY, MinX, MaxX). Any edge will do for a side without an enemy.
pub(super) fn retreat_edge(map: &ArenaMap, units: &[Unit], faction: u32) -> Edge {
    let Some(own) = mean_start(units, |f| f == faction) else {
        return Edge::MinY;
    };
    let away = mean_start(units, |f| is_hostile(f, faction))
        .map(|enemy| (own.x - enemy.x, own.y - enemy.y));
    let leads_away = |edge: Edge| {
        let (ex, ey) = edge.direction();
        away.is_none_or(|(x, y)| ex * x + ey * y >= AWAY_COS * x.hypot(y))
    };
    let mut best: Option<Edge> = None;
    for edge in Edge::ORDER.into_iter().filter(|&e| leads_away(e)) {
        let nearer = |b: Edge| edge.distance(map, own) < b.distance(map, own) - 1e-9;
        if best.is_none_or(nearer) {
            best = Some(edge);
        }
    }
    best.unwrap_or(Edge::MinY)
}

#[cfg(test)]
#[path = "edge_tests.rs"]
mod tests;
