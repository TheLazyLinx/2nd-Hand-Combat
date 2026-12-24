//! Three-state spotting for far sight (ADR 0016 recognition amendment): beyond
//! `TUNING.sight_near_radius` a man the observer can detect is first only a cue, a patch of ground
//! where something showed, and becomes an identified target once the observer has watched him long
//! enough. Only an identified man enters the observer's sightings, so only he can be shot at
//! directly, remembered, reported, or shown; a cue serves the observer's own area fire alone.
//!
//! Identification takes `ID_SECONDS_AT_FULL_RANGE` at the observer's full spotting budget against
//! this man (`spotting_range × conspicuity`), proportionally less closer in: about a second per
//! 100 m for a 300 m observer and a man standing in the open. A lowered body, vegetation along
//! the line and a wall or crest hiding part of him slow it; a man moving, or one whose shot has drawn the eye, is identified twice as
//! fast. Watching counts only on consecutive checks (the far sample cadence, or every pass while
//! a shot reveals him). An identified man who drops out of view is recognised at once if he
//! shows again within `AIM_HOLD_SECONDS` near where he was; otherwise half the earlier progress
//! still counts. Progress is forgotten `TUNING.memory_expiry_ticks` after he was last detected.
//!
//! In view since: the observer also keeps the tick since which he has had each far man in view
//! without a break longer than the far sample interval. A man who has only just shown himself is
//! a fleeting target to him (`aim::timing`, the hurried shot).
//!
//! Range estimate (ADR 0030 §3): on identifying a far man the observer judges his range with a
//! relative error fixed for as long as he keeps him identified, so repeated shots keep it. It is
//! bounded by `RANGE_ERROR_MAX`, halved when his binoculars are up, and drawn from a hash of
//! observer, target and identification tick, never from the battle's random stream. A man
//! identified within near sight is judged exactly. Identifying him afresh draws a new estimate.
//!
//! Invariants:
//! - Deterministic and free of randomness: the main random stream is never drawn.
//! - Reads only what the observer detected himself: positions are those of his own detections.
//! - Pairs within `sight_near_radius` are identified at once, so legacy sight (14 m) is unchanged.

use crate::{
    aim::AIM_HOLD_SECONDS,
    definitions::{STEP, TUNING},
    map,
    terrain::Terrain,
    types::Point,
    unit::Unit,
};

/// Seconds to identify a man standing in the open at the edge of the observer's spotting budget
/// against him (provisional: a 300 m observer identifies such a man at 200 m in 2 s).
pub(crate) const ID_SECONDS_AT_FULL_RANGE: f64 = 3.0;
/// A shot draws the eye: identification runs this much faster while it reveals the firer.
pub(crate) const REVEALED_ID_RATE: f64 = 2.0;
/// A moving man catches the eye: identification runs this much faster while he moves.
pub(crate) const MOVING_ID_RATE: f64 = 2.0;
/// He counts as moving when he shifts more than this over the far sample interval, in proportion
/// between closer checks: a shot has him checked every tick.
const MOVING_M: f64 = 0.3;
/// Vegetation slows identification by its spotting cost per metre, up to this factor.
const MAX_CONCEALMENT: f64 = 4.0;
/// A wall or crest slows identification by the share of the man it hides (a third in view takes
/// three times as long), up to this factor when only his eyes show.
const MAX_WALL_COVER: f64 = 4.0;
/// An identified man showing again within the hold window is recognised within this distance.
pub(crate) const RECOGNISE_WITHIN_M: f64 = 3.0;
/// Progress kept toward re-identifying a man who was identified but lost for too long.
const RESUMED_PROGRESS: f64 = 0.5;
/// Largest relative error in judging a far man's range (provisional): a triangular spread over
/// `±RANGE_ERROR_MAX`, about 10% standard deviation.
pub(crate) const RANGE_ERROR_MAX: f64 = 0.25;
const RANGE_SALT: u64 = 0x5241_4e47_4531_3931;

/// What the observer knows of one far man he has detected.
#[derive(Clone, Copy, Debug)]
struct Acquaintance {
    index: usize,
    /// Share of the identification time watched so far (`>= 1.0` once identified).
    progress: f64,
    /// Tick and position of the observer's last detection of him.
    last_tick: u32,
    last_position: Point,
    /// Tick and position of the observer's last identification of him.
    identified: Option<(u32, Point)>,
    /// His relative error in judging this man's range, fixed on identification.
    range_error: f64,
    /// Tick since which the observer has had him in view without a break.
    in_view_since: u32,
}

impl Acquaintance {
    /// Notes a detection at `tick`: a break in view longer than the far sample interval starts
    /// the time in view again.
    fn seen(&mut self, tick: u32, position: Point) {
        if tick.saturating_sub(self.last_tick) > TUNING.sight_far_refresh_ticks {
            self.in_view_since = tick;
        }
        self.last_tick = tick;
        self.last_position = position;
    }
}

/// A detected but unidentified man, as the observer saw him: a patch of ground, not a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cue {
    pub position: Point,
    pub tick: u32,
}

/// One observer's recognition of far men, sorted by unit index.
#[derive(Clone, Default)]
pub(crate) struct Recognition {
    known: Vec<Acquaintance>,
    seed: u32,
    /// He was ducked behind cover on his last pass, so not looking (`perception.rs`).
    pub(crate) eyes_down: bool,
}

#[inline]
fn hold_ticks() -> u32 {
    (AIM_HOLD_SECONDS / STEP).round() as u32
}

impl Recognition {
    /// An observer's recognition in a battle played with `seed`.
    pub(crate) fn seeded(seed: u32) -> Self {
        Self {
            known: Vec::new(),
            seed,
            eyes_down: false,
        }
    }

    /// The battle seed salting his range estimates.
    pub(crate) fn seed(&self) -> u32 {
        self.seed
    }

    /// Forgets men not detected within `TUNING.memory_expiry_ticks`.
    pub(crate) fn forget_stale(&mut self, tick: u32) {
        self.known
            .retain(|a| tick.saturating_sub(a.last_tick) <= TUNING.memory_expiry_ticks);
    }

    /// Records that unit `j`, within near sight, is identified at `position`, with his range
    /// judged exactly.
    pub(crate) fn identify(&mut self, j: usize, position: Point, tick: u32) {
        let mut a = Acquaintance {
            index: j,
            progress: 1.0,
            last_tick: tick,
            last_position: position,
            identified: Some((tick, position)),
            range_error: 0.0,
            in_view_since: tick,
        };
        match self.known.binary_search_by_key(&j, |a| a.index) {
            Ok(k) => {
                let was = self.known[k];
                if tick.saturating_sub(was.last_tick) <= TUNING.sight_far_refresh_ticks {
                    a.in_view_since = was.in_view_since;
                }
                self.known[k] = a;
            }
            Err(k) => self.known.insert(k, a),
        }
    }

    /// Tick since which he has had unit `j` in view without a break, if he has detected him.
    pub(crate) fn in_view_since(&self, j: usize) -> Option<u32> {
        self.known
            .binary_search_by_key(&j, |a| a.index)
            .ok()
            .map(|k| self.known[k].in_view_since)
    }

    /// Records a far detection of unit `j` at `position`. Returns his range error if he is
    /// identified: the one already held if he is recognised, else `new_error()`. `id_seconds` is
    /// his identification time now; `rate` speeds it (a revealing shot).
    pub(crate) fn detect(
        &mut self,
        j: usize,
        position: Point,
        tick: u32,
        id_seconds: impl FnOnce() -> f64,
        rate: f64,
        new_error: impl FnOnce() -> f64,
    ) -> Option<f64> {
        let k = match self.known.binary_search_by_key(&j, |a| a.index) {
            Ok(k) => k,
            Err(k) => {
                // First noticed: nothing watched yet.
                self.known.insert(
                    k,
                    Acquaintance {
                        index: j,
                        progress: 0.0,
                        last_tick: tick,
                        last_position: position,
                        identified: None,
                        range_error: 0.0,
                        in_view_since: tick,
                    },
                );
                return None;
            }
        };
        let a = &mut self.known[k];
        if let Some((seen_tick, seen_at)) = a.identified {
            if tick.saturating_sub(seen_tick) <= hold_ticks()
                && seen_at.distance(position) <= RECOGNISE_WITHIN_M
            {
                a.identified = Some((tick, position));
                a.seen(tick, position);
                return Some(a.range_error);
            }
            a.identified = None;
            a.progress = a.progress.min(RESUMED_PROGRESS);
        }
        let gap = tick.saturating_sub(a.last_tick);
        if gap > 0 && gap <= TUNING.sight_far_refresh_ticks {
            let share = f64::from(gap) / f64::from(TUNING.sight_far_refresh_ticks);
            let moving = a.last_position.distance(position) > MOVING_M * share;
            let rate = rate * if moving { MOVING_ID_RATE } else { 1.0 };
            a.progress += gap as f64 * STEP * rate / id_seconds().max(1e-9);
        }
        a.seen(tick, position);
        if a.progress >= 1.0 {
            a.identified = Some((tick, position));
            a.range_error = new_error();
            return Some(a.range_error);
        }
        None
    }

    /// The observer's freshest cue: the most recently detected man he has not identified.
    pub(crate) fn cue(&self) -> Option<Cue> {
        self.known
            .iter()
            .filter(|a| a.identified.is_none())
            .max_by(|a, b| a.last_tick.cmp(&b.last_tick).then(b.index.cmp(&a.index)))
            .map(|a| Cue {
                position: a.last_position,
                tick: a.last_tick,
            })
    }
}

/// Observer `observer`'s relative error in judging the range of unit `target`, identified on
/// `tick` in a battle played with `seed`: triangular over `±RANGE_ERROR_MAX`, halved with
/// binoculars up.
pub(crate) fn range_error(seed: u32, observer: u32, target: u32, tick: u32, glasses: bool) -> f64 {
    let mut state = (RANGE_SALT ^ u64::from(seed).wrapping_mul(0xbf58_476d_1ce4_e5b9))
        ^ (u64::from(observer) << 32 | u64::from(target)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(tick).rotate_left(17);
    let spread = crate::dispersion::next_uniform(&mut state)
        + crate::dispersion::next_uniform(&mut state)
        - 1.0;
    spread * RANGE_ERROR_MAX * if glasses { 0.5 } else { 1.0 }
}

/// Seconds for observer `me` (spotting range `range` this tick) to identify `target`, detected at
/// `position`: the share of his budget the distance uses, a lowered body, vegetation, and how much
/// of him a wall or crest hides.
pub(crate) fn id_seconds(
    terrain: Terrain<'_>,
    me: &Unit,
    range: f64,
    target: &Unit,
    position: Point,
) -> f64 {
    let body = target.body();
    let distance = me.nav.position.distance(position);
    let budget = range * body.conspicuity();
    let lowered = (target.standing_def.body_height / body.body_height().max(1e-6))
        .max(1.0)
        .sqrt();
    let cost = map::spotting_cost_t(terrain, me.nav.position, position, me.body(), body);
    let concealment = (cost / distance.max(1e-6)).clamp(1.0, MAX_CONCEALMENT);
    let in_view = map::body_in_view_t(
        terrain,
        me.nav.position,
        position,
        me.body().eye_height(),
        body,
    );
    let behind_wall = (1.0 / in_view).min(MAX_WALL_COVER);
    ID_SECONDS_AT_FULL_RANGE * distance / budget.max(1e-6) * lowered * concealment * behind_wall
}

#[cfg(test)]
#[path = "recognition_tests.rs"]
mod tests;
