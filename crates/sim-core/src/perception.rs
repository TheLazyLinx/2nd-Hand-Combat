//! Per-unit enemy spotting and incremental post-movement observation refresh via `SpatialGrid`.
//!
//! Distance-tiered sight (ADR 0016 §7 amendment): a hostile within `TUNING.sight_near_radius`
//! is checked every pass. A farther hostile is checked fresh only on the observer's sample tick
//! (every `TUNING.sight_far_refresh_ticks` ticks, staggered by observer ID) in the pre-movement
//! pass. Otherwise it keeps the observer's last result for it: last tick's post-movement list
//! before movement, this tick's pre-movement list after it. A revealed far hostile not currently
//! seen is checked every pass, so muzzle flashes are noticed at once. An observer ducked behind
//! cover between shots (ADR 0027) holds every pair, near ones included, until he is back up.
//!
//! Three-state spotting (`recognition.rs`): a far hostile the observer detects is only a cue until
//! he has watched him long enough to identify him; only identified men enter his sightings. Near
//! pairs are identified at once.
//!
//! Invariants:
//! - Results are deterministic and read only the observer's own previous sight, never an
//!   unseen enemy's position; held results are the observer's own earlier sight.
//! - Every pair within `sight_near_radius` (all legacy pairs: legacy spotting range is 14 m)
//!   matches a full pairwise scan exactly, so legacy outcomes stay bit-identical.

use crate::{
    definitions::TUNING,
    map,
    recognition::{self, Cue, Recognition},
    types::is_hostile,
    types::Point,
    unit::{Body, Unit},
    world::WorldView,
};

/// One enemy sighting held by an observer.
///
/// For near pairs (within `sight_near_radius`), fresh sample ticks, and muzzle-flash reveals,
/// `fresh == true` and `(position, body, observed_tick)` reflect the current tick. For held far
/// pairs between sample ticks, `fresh == false` and `(position, body, observed_tick)` remain
/// frozen at the last confirmed sample so unseen movement behind cover never leaks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sighting {
    pub index: usize,
    pub position: Point,
    pub body: Body,
    pub observed_tick: u32,
    pub fresh: bool,
    /// The observer's relative error in judging this man's range (`recognition.rs`).
    pub range_error: f64,
    /// Tick since which the observer has had him in view without a break (`recognition.rs`);
    /// 0 when the observer keeps no recognition (near sight only).
    pub in_view_since: u32,
}

impl PartialEq for Sighting {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
            && self.position == other.position
            && std::ptr::eq(self.body.spec, other.body.spec)
            && self.body.crouch.to_bits() == other.body.crouch.to_bits()
            && self.observed_tick == other.observed_tick
            && self.fresh == other.fresh
            && self.range_error.to_bits() == other.range_error.to_bits()
            && self.in_view_since == other.in_view_since
    }
}

/// Sight state kept across passes: reusable marks for one observer's previous sight list (no
/// per-tick allocation), and each observer's recognition of far men, indexed by observer.
#[derive(Default)]
pub(crate) struct SightMarks {
    held: HeldMarks,
    recognition: Vec<Recognition>,
    /// The battle seed, salting each observer's range estimates (`recognition.rs`).
    seed: u32,
}

impl SightMarks {
    /// Sight state for a battle played with `seed`.
    pub(crate) fn seeded(seed: u32) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// Observer `i`'s freshest cue: a far man he detected but has not identified.
    pub(crate) fn cue(&self, i: usize) -> Option<Cue> {
        self.recognition.get(i).and_then(Recognition::cue)
    }

    /// Has observer `i` identify unit `j` at `position` on `tick` (tests and bench fixtures).
    pub(crate) fn identify(
        &mut self,
        units: usize,
        i: usize,
        j: usize,
        position: Point,
        tick: u32,
    ) {
        self.split(units).1[i].identify(j, position, tick);
    }

    fn split(&mut self, units: usize) -> (&mut HeldMarks, &mut [Recognition]) {
        if self.recognition.len() < units {
            let seed = self.seed;
            self.recognition
                .resize_with(units, || Recognition::seeded(seed));
        }
        (&mut self.held, &mut self.recognition)
    }
}

#[derive(Default)]
struct HeldMarks {
    stamp: Vec<u32>,
    held: Vec<Option<Sighting>>,
    current: u32,
}

impl HeldMarks {
    fn load(&mut self, units: usize, previous: &[Sighting]) {
        if self.stamp.len() < units {
            self.stamp.resize(units, 0);
            self.held.resize(units, None);
        }
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            self.stamp.fill(0);
            self.current = 1;
        }
        for &s in previous {
            self.stamp[s.index] = self.current;
            self.held[s.index] = Some(s);
        }
    }

    #[inline]
    fn get(&self, j: usize) -> Option<Sighting> {
        (self.stamp[j] == self.current)
            .then(|| self.held[j])
            .flatten()
    }
}

/// Whether the pre-movement pass on `tick` checks far pairs fresh for observer `id`, on the shared
/// per-unit phase (`schedule::due`) so consecutive unit IDs interleave across the refresh window.
#[inline]
pub(crate) fn far_sample_due(id: u32, tick: u32) -> bool {
    crate::schedule::due(id, tick, TUNING.sight_far_refresh_ticks)
}

#[inline]
fn sort_seen(units: &[Unit], observer_pos: Point, seen: &mut [Sighting]) {
    seen.sort_by(|a, b| {
        observer_pos
            .distance(a.position)
            .total_cmp(&observer_pos.distance(b.position))
            .then(
                units[a.index]
                    .placement
                    .id
                    .cmp(&units[b.index].placement.id),
            )
    });
}

/// Sight of hostile `j` at `target_pos` by observer `me`, whose spotting range against a
/// conspicuity-1.0 target is `range` (`Unit::spotting_range`, read once per pass). `held` is `Some(previous_sighting)`
/// when the pass does not sample far pairs fresh; held far sightings retain their earlier sampled
/// position, posture, and tick instead of disclosing live movement between samples. An observer
/// ducked behind cover (ADR 0027) is not looking: he holds near pairs too. A far man detected
/// fresh counts only once `rec` has him identified; until then he is a cue.
#[inline]
#[allow(
    clippy::too_many_arguments,
    reason = "the hot sight check takes its pair state flat"
)]
fn sight(
    world: WorldView<'_>,
    me: &Unit,
    range: f64,
    j: usize,
    target_pos: Point,
    revealed: bool,
    held: Option<Option<Sighting>>,
    rec: &mut Recognition,
) -> Option<Sighting> {
    let (units, terrain, tick) = (world.units, world.terrain, world.tick);
    let target = &units[j];
    // Per-target budget: exactly `range` for conspicuity 1.0 (legacy-identical).
    let r = range * target.def.conspicuity;
    let dx = target_pos.x - me.nav.position.x;
    let dy = target_pos.y - me.nav.position.y;
    let d2 = dx * dx + dy * dy;
    if d2 > (r + 1e-6) * (r + 1e-6) {
        return None;
    }
    // Surrendered soldiers are no longer threats (ADR 0014); legacy units never surrender.
    if target.is_surrendered() {
        return None;
    }
    let near = TUNING.sight_near_radius;
    if let Some(prev) = held {
        if me.combat.duck.ducked || d2 > near * near {
            if let Some(s) = prev {
                return Some(Sighting {
                    index: j,
                    position: s.position,
                    body: s.body,
                    observed_tick: s.observed_tick,
                    fresh: false,
                    range_error: s.range_error,
                    in_view_since: s.in_view_since,
                });
            }
            if !revealed {
                return None;
            }
        }
    }
    if !map::detectable_t(
        terrain,
        me.nav.position,
        target_pos,
        me.body(),
        range,
        target.body(),
        revealed,
    ) {
        return None;
    }
    let mut range_error = 0.0;
    if d2 > near * near {
        let rate = if revealed {
            recognition::REVEALED_ID_RATE
        } else {
            1.0
        };
        let id_seconds = || recognition::id_seconds(terrain, me, range, target, target_pos);
        let seed = rec.seed();
        let new_error = || {
            let glasses = me.perception.optics_range > 0.0;
            let (me_id, target_id) = (me.placement.id, target.placement.id);
            recognition::range_error(seed, me_id, target_id, tick, glasses)
        };
        range_error = rec.detect(j, target_pos, tick, id_seconds, rate, new_error)?;
    } else if range > near {
        // Identified at once; remembered so he stays known if he moves out beyond near sight.
        rec.identify(j, target_pos, tick);
    }
    Some(Sighting {
        index: j,
        position: target_pos,
        body: target.body(),
        observed_tick: tick,
        fresh: true,
        range_error,
        in_view_since: rec.in_view_since(j).unwrap_or(0),
    })
}

/// Full observation pass for one observer. `previous` is the observer's last sight list, held
/// for far pairs unless `sample` is set (fresh checks for every pair).
pub(crate) fn observe_all_with_grid(
    world: WorldView<'_>,
    index: usize,
    previous: &[Sighting],
    sample: bool,
    marks: &mut SightMarks,
    out: &mut Vec<Sighting>,
) {
    let (units, spatial, tick) = (world.units, world.spatial, world.tick);
    out.clear();
    let me = &units[index];
    if !me.can_act() {
        return;
    }
    // A ducked observer holds what he saw when he got down (ADR 0027).
    let sample = sample && !me.combat.duck.ducked;
    let (marks, recognition) = marks.split(units.len());
    let rec = &mut recognition[index];
    rec.forget_stale(tick);
    if !sample {
        marks.load(units.len(), previous);
    }
    let my_faction = me.placement.faction;
    let range = me.spotting_range();
    let query = range * crate::definitions::max_conspicuity();
    spatial.query_hostile_radius(me.nav.position, query, my_faction, |entry| {
        if !is_hostile(my_faction, entry.faction) {
            return;
        }
        let j = entry.index();
        let held = (!sample).then(|| marks.get(j));
        if let Some(s) = sight(
            world,
            me,
            range,
            j,
            entry.position,
            tick < entry.revealed_until,
            held,
            rec,
        ) {
            out.push(s);
        }
    });
    sort_seen(units, me.nav.position, out);
}

/// Refreshes observations after movement by reusing pre-movement results for stationary pairs
/// and far pairs, and querying the updated `SpatialGrid` for moved units within spotting range.
pub(crate) fn refresh_post_movement(
    world: WorldView<'_>,
    pre: &[Vec<Sighting>],
    moved: &[bool],
    marks: &mut SightMarks,
    post: &mut [Vec<Sighting>],
) {
    let (units, spatial, tick) = (world.units, world.spatial, world.tick);
    if !moved.iter().any(|&m| m) {
        for (i, (dst, src)) in post.iter_mut().zip(pre).enumerate() {
            dst.clear();
            if !units[i].can_act() {
                continue;
            }
            // Drop any hostile that surrendered or fled during this tick's morale stage.
            dst.extend(src.iter().copied().filter(|s| units[s.index].can_act()));
        }
        return;
    }
    for (i, u) in units.iter().enumerate() {
        if !u.can_act() {
            post[i].clear();
            continue;
        }
        if moved[i] {
            observe_all_with_grid(world, i, &pre[i], false, marks, &mut post[i]);
            continue;
        }
        let dst = &mut post[i];
        dst.clear();
        for &s in &pre[i] {
            if !moved[s.index] && units[s.index].can_act() {
                dst.push(s);
            }
        }
        let (marks, recognition) = marks.split(units.len());
        let rec = &mut recognition[i];
        marks.load(units.len(), &pre[i]);
        let my_faction = u.placement.faction;
        let mut added_moved = false;
        let range = u.spotting_range();
        let query = range * crate::definitions::max_conspicuity();
        spatial.query_hostile_radius(u.nav.position, query, my_faction, |entry| {
            let j = entry.index();
            if !moved[j] || !is_hostile(my_faction, entry.faction) {
                return;
            }
            if let Some(s) = sight(
                world,
                u,
                range,
                j,
                entry.position,
                tick < entry.revealed_until,
                Some(marks.get(j)),
                rec,
            ) {
                dst.push(s);
                added_moved = true;
            }
        });
        if added_moved {
            sort_seen(units, u.nav.position, dst);
        }
    }
}

#[cfg(test)]
#[path = "perception_test_support.rs"]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::*;

#[cfg(test)]
#[path = "perception_tests.rs"]
mod tests;
