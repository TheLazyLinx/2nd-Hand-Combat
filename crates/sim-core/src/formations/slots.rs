//! Data-driven formation specs, leader-anchored slot offsets, obstacle projection, and
//! leader/follower cohesion pacing (ADR 0018 §2).
//!
//! Invariant: slot indices are deterministic (ordered by position, ties by unit ID) with zero RNG.

use crate::{map, terrain::Terrain, types::*, unit::Unit};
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
/// A man within this distance of a column's axis stands in neither file (`order_followers`).
const COLUMN_AXIS_DEADBAND_M: f64 = 0.25;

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

/// Orders a squad's followers for slot assignment, rank 0 first, by where they stand, so nobody
/// crosses through the squad to reach his slot. `order` holds `(_, unit index)` pairs; ties go
/// to the lower index (unit ID).
///
/// - `Line` / `SkirmishLine`: left to right across the heading, so a squad facing west or
///   wheeling 180° never swaps flanks.
/// - `Column` (two files; even ranks the left file, odd ranks the right): each man takes the file
///   on his side of the column's axis, front to back, so he keeps the file he stands in whichever
///   way the column faces (a column laid with its files the other way round used
///   to swap files as it moved off). A side with more men than its file holds sends its rearmost
///   men to the other file; a man on the axis (a single file) joins the shorter file.
/// - `Loose`: member order (every slot is the leader's position).
pub(crate) fn order_followers(
    formation: Formation,
    heading: (f64, f64),
    leader_pos: Point,
    order: &mut [(f64, usize)],
    position: impl Fn(usize) -> Point,
) {
    let (hx, hy) = heading;
    let (rx, ry) = (-hy, hx);
    let lateral = |idx: usize| {
        let p = position(idx);
        (p.x - leader_pos.x) * rx + (p.y - leader_pos.y) * ry
    };
    let by_key = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    match formation {
        Formation::Line | Formation::SkirmishLine => {
            order.iter_mut().for_each(|e| e.0 = lateral(e.1));
            order.sort_by(by_key);
        }
        Formation::Column => {
            // Front to back first.
            order.iter_mut().for_each(|e| {
                let p = position(e.1);
                e.0 = -((p.x - leader_pos.x) * hx + (p.y - leader_pos.y) * hy);
            });
            order.sort_by(by_key);
            // Then the file on his side, as rank `2k` (left) or `2k + 1` (right).
            let (left_slots, right_slots) = (order.len().div_ceil(2), order.len() / 2);
            let (mut left, mut right) = (0usize, 0usize);
            for e in order.iter_mut() {
                let side = lateral(e.1);
                let wants_left = if side.abs() < COLUMN_AXIS_DEADBAND_M {
                    left <= right
                } else {
                    side < 0.0
                };
                let goes_left = if wants_left {
                    left < left_slots
                } else {
                    right >= right_slots
                };
                e.0 = if goes_left {
                    left += 1;
                    (2 * (left - 1)) as f64
                } else {
                    right += 1;
                    (2 * (right - 1) + 1) as f64
                };
            }
            order.sort_by(by_key);
        }
        Formation::Loose => {}
    }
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

/// Column-to-line shakeout bounds (ADR 0031 §3): a squad of `SHAKEOUT_SMALL_SQUAD` or fewer
/// takes the shorter time, one of `SHAKEOUT_LARGE_SQUAD` or more the longer, linear between.
const SHAKEOUT_SECONDS: (f64, f64) = (12.0, 18.0);
const SHAKEOUT_SMALL_SQUAD: usize = 6;
const SHAKEOUT_LARGE_SQUAD: usize = 16;

/// Seconds a squad of `members` takes to shake out of march column into a firing line, before
/// `deployment_inertia` scaling (ADR 0031 §3, amending ADR 0018 §6's 5–6 s).
pub(crate) fn column_shakeout_seconds(members: usize) -> f64 {
    let span = (SHAKEOUT_LARGE_SQUAD - SHAKEOUT_SMALL_SQUAD) as f64;
    let frac = (members.saturating_sub(SHAKEOUT_SMALL_SQUAD) as f64 / span).min(1.0);
    SHAKEOUT_SECONDS.0 + (SHAKEOUT_SECONDS.1 - SHAKEOUT_SECONDS.0) * frac
}

/// Formation transition duration in seconds for a squad of `members`, before
/// `deployment_inertia` scaling (ADR 0018 §6; column shakeout ADR 0031 §3).
pub(crate) fn reorg_seconds(from: Formation, to: Formation, members: usize) -> f64 {
    match (from, to) {
        (Formation::Column, Formation::Line | Formation::SkirmishLine) => {
            column_shakeout_seconds(members)
        }
        _ => reorg_base_seconds(from, to),
    }
}

/// Transition duration in seconds, other than out of column, before `deployment_inertia`
/// scaling (ADR 0018 §6).
const fn reorg_base_seconds(from: Formation, to: Formation) -> f64 {
    if matches!(to, Formation::Loose) {
        return 0.0;
    }
    match (from, to) {
        (Formation::Line, Formation::SkirmishLine) | (Formation::SkirmishLine, Formation::Line) => {
            3.0
        }
        (Formation::Line | Formation::SkirmishLine | Formation::Loose, Formation::Column) => 4.0,
        (Formation::Loose, Formation::Line | Formation::SkirmishLine) => 3.0,
        _ => 0.0,
    }
}

impl super::FormationSystem {
    /// The way the squad of the man at `unit_idx` faces: where it marches, or once halted the
    /// front it keeps until a threat lies well off it. `None` for a man without a squad, one in
    /// loose order, or before the squad has faced anywhere.
    pub(crate) fn squad_front(&self, unit_idx: usize) -> Option<(f64, f64)> {
        let g = &self.groups[(*self.unit_group_idx.get(unit_idx)?)?];
        (g.heading_initialized && g.active_formation != Formation::Loose).then_some(g.heading)
    }
}

/// Deterministic heading from the goal a leader marches to > primary known threat memory > next
/// patrol waypoint. A squad that is not marching keeps its `front` until its threat lies a wheel
/// away from it: it does not turn for each new contact, or for its leader's shift to cover.
pub(crate) fn compute_heading(
    leader: &Unit,
    scenario: &Scenario,
    front: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    let pos = leader.nav.position;
    let march = leader.marching_to();
    let target = march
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
    let toward = (len > 1e-6).then_some((dx / len, dy / len))?;
    let kept = front.filter(|f| {
        march.is_none() && f.0 * toward.0 + f.1 * toward.1 >= super::WHEEL_COS_THRESHOLD
    });
    Some(kept.unwrap_or(toward))
}
