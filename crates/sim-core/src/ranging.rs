//! The leader's range call (BAL-1 step 2; ADR 0030 §3, range-estimate amendment): a group's
//! acting leader calls the range he judges to each far man he has identified, and every member
//! within his voice range who has identified the same man sets his sights for that range rather
//! than his own judgement. A section therefore shares one estimate, right or wrong.
//!
//! The call is a distance, not a share of it: a member's relative error becomes the called range
//! over his own distance to the man, less one. Men within `TUNING.sight_near_radius` of the
//! target judge it themselves, exactly (`recognition.rs`), so legacy fights are untouched.
//!
//! Invariants:
//! - Reads only sightings (each man's own observed positions and judged errors), group
//!   membership, and who is in earshot; never an unseen man's position.
//! - Deterministic; draws no randomness. Nothing a member sees or misses changes the call.

use crate::{
    definitions::TUNING, groups, morale, perception::Sighting, types::GroupDefinition, unit::Unit,
};

/// One far man the leader has identified, and the range he calls to him.
#[derive(Clone, Copy)]
pub(crate) struct Call {
    index: usize,
    range: f64,
}

/// Sets each group member's range error on far men his leader has identified and called.
/// `calls` is reusable scratch.
pub(crate) fn apply_called_ranges(
    groups: &[GroupDefinition],
    units: &[Unit],
    sightings: &mut [Vec<Sighting>],
    calls: &mut Vec<Call>,
) {
    let near = TUNING.sight_near_radius;
    for g in groups {
        let Some(leader_id) = groups::acting_leader(groups, units, g.id) else {
            continue;
        };
        let Ok(l) = units.binary_search_by_key(&leader_id, |u| u.placement.id) else {
            continue;
        };
        let leader = &units[l];
        calls.clear();
        calls.extend(sightings[l].iter().filter_map(|s| {
            let d = leader.nav.position.distance(s.position);
            (d > near).then_some(Call {
                index: s.index,
                range: d * (1.0 + s.range_error),
            })
        }));
        if calls.is_empty() {
            continue;
        }
        for (i, member) in units.iter().enumerate() {
            if i == l
                || member.placement.group != Some(g.id)
                || !member.can_act()
                || member.nav.position.distance(leader.nav.position)
                    > morale::noise::effective_voice_range(member, leader)
            {
                continue;
            }
            for s in &mut sightings[i] {
                let d = member.nav.position.distance(s.position);
                if d <= near {
                    continue;
                }
                if let Some(call) = calls.iter().find(|c| c.index == s.index) {
                    s.range_error = call.range / d - 1.0;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "ranging_tests.rs"]
mod tests;
