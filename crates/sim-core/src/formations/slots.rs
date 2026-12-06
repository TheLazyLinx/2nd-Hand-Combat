//! Data-driven formation specs, leader-anchored slot offsets, obstacle projection, and
//! leader/follower cohesion pacing (ADR 0018 §2).
//!
//! Invariant: slot indices are deterministic in ascending follower unit-ID order with zero RNG.

use crate::{map, terrain::Terrain, types::*, unit::Unit};
use std::collections::HashSet;
use std::f64::consts::FRAC_PI_4;

/// Static geometry and movement tuning for one `Formation` variant (ADR 0018 §2).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FormationSpec {
    pub default_lateral: f64,
    pub default_depth: f64,
    /// Positive = leader stands behind the formation centre (followers sit forward of leader);
    /// negative = leader stands ahead of the formation (followers trail behind leader).
    pub follower_depth_origin: f64,
    pub road_speed_bonus: f64,
}

// Provisional pacing constants (ADR 0018 §2).
const LEADER_PACE_FREE_LAG_M: f64 = 4.0;
const LEADER_PACE_MAX_LAG_M: f64 = 12.0;
const LEADER_PACE_MIN_FACTOR: f64 = 0.60;
const FOLLOWER_CATCHUP_START_LAG_M: f64 = 2.5;
const FOLLOWER_CATCHUP_SPAN_M: f64 = 6.0;
const FOLLOWER_CATCHUP_MAX_BONUS: f64 = 0.15;
const PROJECT_RADII: [f64; 6] = [0.5, 1.0, 1.5, 2.0, 2.5, 3.0];

pub(crate) const fn spec(formation: Formation) -> FormationSpec {
    match formation {
        Formation::Loose => FormationSpec {
            default_lateral: 0.0,
            default_depth: 0.0,
            follower_depth_origin: 0.0,
            road_speed_bonus: 1.0,
        },
        Formation::Line => FormationSpec {
            default_lateral: 1.5,
            default_depth: 1.5,
            follower_depth_origin: 2.5,
            road_speed_bonus: 1.0,
        },
        Formation::SkirmishLine => FormationSpec {
            default_lateral: 5.0,
            default_depth: 0.0,
            follower_depth_origin: 4.0,
            road_speed_bonus: 1.0,
        },
        Formation::Column => FormationSpec {
            default_lateral: 1.5,
            default_depth: 1.8,
            follower_depth_origin: -1.5,
            road_speed_bonus: 1.10,
        },
    }
}

/// Computes local `(lateral, depth)` offset for follower `rank_idx` out of `follower_count`.
/// `+depth` is forward along group heading; `+lateral` is to the right of heading.
pub(crate) fn local_offset(
    formation: Formation,
    rank_idx: usize,
    follower_count: usize,
    spacing_override: f64,
) -> (f64, f64) {
    let sp = spec(formation);
    let lateral_step = if spacing_override > 0.0 {
        spacing_override
    } else {
        sp.default_lateral
    };
    let depth_step = if spacing_override > 0.0 && sp.default_depth > 0.0 {
        spacing_override.max(1.2)
    } else {
        sp.default_depth
    };

    match formation {
        Formation::Loose => (0.0, 0.0),
        Formation::Line => {
            // Single firing rank (ADR 0018 Open Question 2 resolved: 2-rank lines clipped front
            // shoulders under 3D `trace_shot` at oblique angles and dispersion).
            let lat = centered_lateral(rank_idx, follower_count, lateral_step);
            (lat, sp.follower_depth_origin)
        }
        Formation::SkirmishLine => {
            let lat = centered_lateral(rank_idx, follower_count, lateral_step);
            (lat, sp.follower_depth_origin)
        }
        Formation::Column => {
            let file = rank_idx % 2;
            let row = rank_idx / 2;
            let lat = if file == 0 {
                -0.5 * lateral_step
            } else {
                0.5 * lateral_step
            };
            let depth = sp.follower_depth_origin - (row as f64) * depth_step;
            (lat, depth)
        }
    }
}

#[inline]
fn centered_lateral(index: usize, count: usize, spacing: f64) -> f64 {
    if count <= 1 {
        return 0.0;
    }
    let center = (count as f64 - 1.0) * 0.5;
    (index as f64 - center) * spacing
}

/// Transforms a local `(lateral, depth)` slot offset into world coordinates anchored at `anchor`
/// oriented along unit vector `heading = (hx, hy)`.
#[inline]
pub(crate) fn world_slot(anchor: Point, heading: (f64, f64), lateral: f64, depth: f64) -> Point {
    let (hx, hy) = heading;
    let (rx, ry) = (-hy, hx);
    Point {
        x: anchor.x + depth * hx + lateral * rx,
        y: anchor.y + depth * hy + lateral * ry,
    }
}

/// Clamps `raw` inside map bounds and searches concentric rings up to `3.0 m` in deterministic
/// angle order when the nominal slot falls on a solid obstacle.
pub(crate) fn project_clear(terrain: Terrain<'_>, raw: Point) -> Point {
    project_clear_toward(terrain, raw, raw)
}

/// Like `project_clear`, but biases ring search directions back toward `anchor` (e.g. a squad
/// leader behind cover) so formation slots hitting a wall project behind cover rather than onto
/// the enemy side of the obstacle.
pub(crate) fn project_clear_toward(terrain: Terrain<'_>, raw: Point, anchor: Point) -> Point {
    let max_x = (terrain.map.width as f64 - 0.5).max(0.5);
    let max_y = (terrain.map.height as f64 - 0.5).max(0.5);
    let clamped = Point {
        x: raw.x.clamp(0.5, max_x),
        y: raw.y.clamp(0.5, max_y),
    };
    if !map::blocked_t(terrain, clamped) {
        return clamped;
    }
    let dx = anchor.x - clamped.x;
    let dy = anchor.y - clamped.y;
    let base_angle = if dx.hypot(dy) > 1e-6 {
        dy.atan2(dx)
    } else {
        0.0
    };
    const ANGLE_OFFSETS: [f64; 8] = [
        0.0,
        FRAC_PI_4,
        -FRAC_PI_4,
        2.0 * FRAC_PI_4,
        -2.0 * FRAC_PI_4,
        3.0 * FRAC_PI_4,
        -3.0 * FRAC_PI_4,
        std::f64::consts::PI,
    ];
    for &radius in &PROJECT_RADII {
        for &offset in &ANGLE_OFFSETS {
            let (s, c) = (base_angle + offset).sin_cos();
            let candidate = Point {
                x: (clamped.x + radius * c).clamp(0.5, max_x),
                y: (clamped.y + radius * s).clamp(0.5, max_y),
            };
            if !map::blocked_t(terrain, candidate) {
                return candidate;
            }
        }
    }
    clamped
}

/// Leader movement throttle from 75th-percentile follower lag (ADR 0018 §2):
/// `1.0` up to `4.0 m`, linear down to `0.60` at `12.0 m`.
pub(crate) fn leader_pace_factor(lags: &mut [f64]) -> f64 {
    if lags.is_empty() {
        return 1.0;
    }
    lags.sort_by(f64::total_cmp);
    let idx = (((lags.len() as f64) * 0.75).ceil() as usize)
        .saturating_sub(1)
        .min(lags.len() - 1);
    let p75 = lags[idx];
    if p75 <= LEADER_PACE_FREE_LAG_M {
        1.0
    } else if p75 >= LEADER_PACE_MAX_LAG_M {
        LEADER_PACE_MIN_FACTOR
    } else {
        let frac =
            (p75 - LEADER_PACE_FREE_LAG_M) / (LEADER_PACE_MAX_LAG_M - LEADER_PACE_FREE_LAG_M);
        1.0 - (1.0 - LEADER_PACE_MIN_FACTOR) * frac
    }
}

/// Follower catch-up speed boost when lagging behind assigned slot (ADR 0018 §2):
/// `1.0` up to `2.5 m`, linear up to `1.15` at `8.5 m`.
#[inline]
pub(crate) fn follower_catchup_factor(lag: f64) -> f64 {
    if lag <= FOLLOWER_CATCHUP_START_LAG_M {
        1.0
    } else {
        (1.0 + FOLLOWER_CATCHUP_MAX_BONUS
            * ((lag - FOLLOWER_CATCHUP_START_LAG_M) / FOLLOWER_CATCHUP_SPAN_M))
            .min(1.0 + FOLLOWER_CATCHUP_MAX_BONUS)
    }
}

/// Base formation transition duration in seconds before `deployment_inertia` scaling (ADR 0018 §6).
pub(crate) const fn reorg_base_seconds(from: Formation, to: Formation) -> f64 {
    if matches!(to, Formation::Loose) {
        return 0.0;
    }
    match (from, to) {
        (Formation::Column, Formation::Line) => 6.0,
        (Formation::Column, Formation::SkirmishLine) => 5.0,
        (Formation::Line, Formation::SkirmishLine) | (Formation::SkirmishLine, Formation::Line) => {
            3.0
        }
        (Formation::Line | Formation::SkirmishLine | Formation::Loose, Formation::Column) => 4.0,
        (Formation::Loose, Formation::Line | Formation::SkirmishLine) => 3.0,
        _ => 0.0,
    }
}

/// Deterministic heading from leader goal > primary known threat memory > next patrol waypoint.
pub(crate) fn compute_heading(leader: &Unit, scenario: &Scenario) -> Option<(f64, f64)> {
    let pos = leader.nav.position;
    let target = leader
        .nav
        .goal
        .filter(|g| pos.distance(*g) > 1.0)
        .or_else(|| leader.perception.primary().map(|m| m.position))
        .or_else(|| {
            let patrol = &scenario.map.patrol;
            if patrol.is_empty() {
                None
            } else {
                Some(patrol[leader.nav.patrol_index % patrol.len()])
            }
        })?;
    let dx = target.x - pos.x;
    let dy = target.y - pos.y;
    let len = dx.hypot(dy);
    (len > 1e-6).then_some((dx / len, dy / len))
}

/// Viewer-scoped set of group IDs visible under `Viewer::Group` (group + descendants).
pub(crate) fn allowed_group_ids(
    viewer: &Viewer,
    group_parents: impl Iterator<Item = (u32, Option<u32>)> + Clone,
) -> Option<HashSet<u32>> {
    let Viewer::Group { group_id } = viewer else {
        return None;
    };
    let mut set = HashSet::new();
    set.insert(*group_id);
    let mut growing = true;
    while growing {
        growing = false;
        for (gid, parent_id) in group_parents.clone() {
            if parent_id.is_some_and(|p| set.contains(&p)) && set.insert(gid) {
                growing = true;
            }
        }
    }
    Some(set)
}
