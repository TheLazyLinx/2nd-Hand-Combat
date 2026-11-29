//! Faction retreat edges for routing and flight (ADR 0014 §6), chosen once at battle start.

use crate::{types::*, unit::Unit};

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
    pub(super) fn direction(self) -> (f64, f64) {
        match self {
            Edge::MinY => (0.0, -1.0),
            Edge::MaxY => (0.0, 1.0),
            Edge::MinX => (-1.0, 0.0),
            Edge::MaxX => (1.0, 0.0),
        }
    }
}

/// Map edge nearest the faction's mean starting position (ties: MinY, MaxY, MinX, MaxX).
pub(super) fn retreat_edge(map: &ArenaMap, units: &[Unit], faction: u32) -> Edge {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0usize);
    for u in units.iter().filter(|u| u.placement.faction == faction) {
        sx += u.placement.position.x;
        sy += u.placement.position.y;
        n += 1;
    }
    if n == 0 {
        return Edge::MinY;
    }
    let mean = Point {
        x: sx / n as f64,
        y: sy / n as f64,
    };
    let mut best = Edge::MinY;
    for edge in Edge::ORDER {
        if edge.distance(map, mean) < best.distance(map, mean) - 1e-9 {
            best = edge;
        }
    }
    best
}
