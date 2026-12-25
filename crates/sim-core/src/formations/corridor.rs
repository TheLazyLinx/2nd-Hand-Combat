//! Corridor-respecting formation slots (ADR 0018 amendment). While a squad's
//! leader moves through a corridor too narrow for its formation (a sunken lane, a cutting, or a
//! gap between obstacles), the followers' slots close up into files inside the corridor, behind
//! the leader, instead of spreading over its banks. The formation reopens once the corridor is
//! wide enough again.
//!
//! Probing sideways from the leader, a bank is ground that rises `CORRIDOR_BANK_RISE_M` above the
//! lowest ground of the last `BANK_RUN_M` probed (a local rise, so a lane cut across a slope still
//! has a downhill bank); the wall is the bank's foot, the first point `BANK_FOOT_RISE_M` above
//! that low ground, so files stay on the floor. An obstacle or the map's edge is a wall too. Only
//! a corridor walled on both sides, with both walls inside the formation's nominal half-width,
//! counts: a hillside, rising on one side only, leaves the formation as it is.
//!
//! Invariants: reads only static terrain and the leader's position and heading (never enemy
//! state); no RNG; slots are a pure function of follower rank.

use crate::{map, terrain::Terrain, types::Point};

/// Local rise of the ground beside the leader that marks a corridor bank (a sunken lane's side).
pub(crate) const CORRIDOR_BANK_RISE_M: f64 = 1.0;
/// Run over which the bank's rise is measured, from the lowest ground probed within it.
const BANK_RUN_M: f64 = 6.0;
/// Rise above the low ground that marks the bank's foot, where the usable floor ends.
const BANK_FOOT_RISE_M: f64 = 0.3;
/// Sideways probe resolution.
const PROBE_STEP_M: f64 = 0.5;
/// Probe samples kept for the bank run (`BANK_RUN_M / PROBE_STEP_M + 1`).
const RUN_SAMPLES: usize = 13;
/// Clearance kept between a slot and a corridor wall.
const WALL_MARGIN_M: f64 = 0.5;
/// Side-by-side spacing of files inside a corridor.
const FILE_SPACING_M: f64 = 1.5;
/// Distance between rows inside a corridor, trailing behind the leader.
const ROW_SPACING_M: f64 = 2.5;

/// Usable room either side of the leader inside a corridor, in metres (`left` toward negative
/// lateral offsets, `right` toward positive ones).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Corridor {
    pub left: f64,
    pub right: f64,
}

/// The corridor around a leader at `pos` moving along unit `heading`, if the formation's nominal
/// slots (out to `half_width` either side) would cross its walls.
pub(crate) fn detect(
    terrain: Terrain<'_>,
    pos: Point,
    heading: (f64, f64),
    half_width: f64,
) -> Option<Corridor> {
    if half_width <= WALL_MARGIN_M {
        return None;
    }
    let reach = half_width + WALL_MARGIN_M;
    let right_dir = (-heading.1, heading.0);
    let right = wall_distance(terrain, pos, right_dir, reach)?;
    let left = wall_distance(terrain, pos, (-right_dir.0, -right_dir.1), reach)?;
    Some(Corridor {
        left: (left - WALL_MARGIN_M).max(0.0),
        right: (right - WALL_MARGIN_M).max(0.0),
    })
}

/// Distance from `pos` along unit `dir` to the nearest corridor wall, if one stands within
/// `reach`: an obstacle or the map's edge, or the foot of a bank. The probe runs on past `reach`
/// by one bank run, so a bank whose foot lies inside `reach` is confirmed even if its top is not.
fn wall_distance(terrain: Terrain<'_>, pos: Point, dir: (f64, f64), reach: f64) -> Option<f64> {
    let (w, h) = (terrain.map.width as f64, terrain.map.height as f64);
    let mut run = [terrain.cache.ground_height(terrain.map, pos); RUN_SAMPLES];
    let mut foot: Option<f64> = None;
    let steps = ((reach + BANK_RUN_M) / PROBE_STEP_M).ceil() as usize;
    for k in 1..=steps {
        let d = k as f64 * PROBE_STEP_M;
        let p = Point {
            x: pos.x + dir.0 * d,
            y: pos.y + dir.1 * d,
        };
        if !(0.0..w).contains(&p.x) || !(0.0..h).contains(&p.y) || map::blocked_t(terrain, p) {
            return (d <= reach).then_some(d);
        }
        let ground = terrain.cache.ground_height(terrain.map, p);
        let rise = ground - run.iter().copied().fold(f64::INFINITY, f64::min);
        if rise < BANK_FOOT_RISE_M {
            foot = None;
            if d > reach {
                return None;
            }
        } else if foot.is_none() {
            if d > reach {
                return None;
            }
            foot = Some(d);
        }
        if rise >= CORRIDOR_BANK_RISE_M {
            return foot;
        }
        run[k % RUN_SAMPLES] = ground;
    }
    None
}

/// Files abreast that `count` men form inside corridor `c`.
fn files(c: Corridor, count: usize) -> usize {
    let width = c.left + c.right;
    ((width / FILE_SPACING_M).floor() as usize + 1).clamp(1, count.max(1))
}

/// Orders the followers for `local_offset`, rank 0 first: the foremost men take the front row, and
/// within a row they stand left to right, so each man keeps his place in the file as it marches.
/// `order` holds `(_, unit index)` pairs; ties go to the lower index (unit ID).
pub(super) fn order_followers(
    c: Corridor,
    heading: (f64, f64),
    anchor: Point,
    order: &mut [(f64, usize)],
    position: impl Fn(usize) -> Point,
) {
    let (hx, hy) = heading;
    let by_key = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    for e in order.iter_mut() {
        let p = position(e.1);
        e.0 = -((p.x - anchor.x) * hx + (p.y - anchor.y) * hy);
    }
    order.sort_by(by_key);
    for row in order.chunks_mut(files(c, order.len())) {
        for e in row.iter_mut() {
            let p = position(e.1);
            e.0 = (p.y - anchor.y) * hx - (p.x - anchor.x) * hy;
        }
        row.sort_by(by_key);
    }
}

/// Local `(lateral, depth)` slot for follower `rank` of `count` inside corridor `c`: as many files
/// abreast as fit at `FILE_SPACING_M`, rows trailing the leader at `ROW_SPACING_M`, each row
/// centred between the walls. `+lateral` is right of the heading, `+depth` is forward.
pub(crate) fn local_offset(c: Corridor, rank: usize, count: usize) -> (f64, f64) {
    let width = c.left + c.right;
    let files = files(c, count);
    let row = rank / files;
    let in_row = files.min(count - row * files);
    let spacing = if in_row > 1 {
        (width / (in_row - 1) as f64).min(FILE_SPACING_M)
    } else {
        0.0
    };
    let centre = 0.5 * (c.right - c.left);
    let file = (rank % files) as f64;
    let lateral = centre + (file - 0.5 * (in_row as f64 - 1.0)) * spacing;
    (lateral, -ROW_SPACING_M * (row as f64 + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_file_when_the_corridor_is_narrower_than_one_spacing() {
        let c = Corridor {
            left: 0.5,
            right: 0.5,
        };
        for rank in 0..4 {
            let (lat, depth) = local_offset(c, rank, 4);
            assert!(lat.abs() < 1e-9, "rank {rank} lateral {lat}");
            assert!((depth + ROW_SPACING_M * (rank as f64 + 1.0)).abs() < 1e-9);
        }
    }

    /// Three rows of two marching east, the rear row the farthest left: a man's row follows from
    /// how far back he is, not from which side of the lane he walks on.
    #[test]
    fn a_man_keeps_his_row_whichever_side_he_walks_on() {
        let c = Corridor {
            left: 1.0,
            right: 1.0,
        };
        let at = [
            (-7.4, -0.9),
            (-7.6, -0.5),
            (-4.9, 0.2),
            (-5.1, -0.1),
            (-2.4, 0.9),
            (-2.6, 0.4),
        ];
        let mut order: Vec<(f64, usize)> = (0..6).map(|i| (0.0, i)).collect();
        let anchor = Point { x: 50.0, y: 20.0 };
        order_followers(c, (1.0, 0.0), anchor, &mut order, |i| Point {
            x: anchor.x + at[i].0,
            y: anchor.y + at[i].1,
        });
        let men: Vec<usize> = order.iter().map(|e| e.1).collect();
        assert_eq!(men, [5, 4, 3, 2, 0, 1]);
    }

    #[test]
    fn files_stay_between_the_walls_and_rows_trail_the_leader() {
        let c = Corridor {
            left: 1.0,
            right: 2.0,
        };
        for rank in 0..9 {
            let (lat, depth) = local_offset(c, rank, 9);
            assert!(
                (-c.left - 1e-9..=c.right + 1e-9).contains(&lat),
                "rank {rank} lateral {lat} outside the corridor"
            );
            assert!(depth < 0.0, "rank {rank} must trail the leader");
        }
    }
}
