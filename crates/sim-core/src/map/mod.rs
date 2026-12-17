//! Static terrain queries parameterized by unit definitions and speed (zero hardcoded infantry
//! constants in query paths). `mod.rs` holds map bounds, clearance, surface and ground-height
//! lookups; `geometry.rs` the cell-boundary crossings a segment makes; `rays.rs` unified ray
//! evaluation (sight, clear shots, shot fractions); `spotting.rs` vegetation spotting cost and
//! detection; `exposure.rs` exposure and aim height; `movement.rs` slope, swept clearance,
//! travel time, and advancing along a segment.
//!
//! Invariant: all `*_t` queries backed by `TerrainCache` match the reference oracles in `oracles.rs`
//! (solid obstacles block at `>=`, ground blocks at `>`, corner grazing blocks both directions).

use crate::{definitions::surface_definition, terrain::Terrain, types::*, unit::Body};

mod exposure;
mod geometry;
mod movement;
mod ray_walk;
mod rays;
mod spans;
mod spotting;
pub(crate) use exposure::*;
pub(crate) use geometry::*;
pub(crate) use movement::*;
pub(crate) use rays::*;
pub(crate) use spotting::*;

pub(crate) const UNIT_RADIUS: f64 = 0.25;
pub(crate) const EPS: f64 = 1e-9;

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

#[cfg(test)]
mod far_end_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use test_support::*;
