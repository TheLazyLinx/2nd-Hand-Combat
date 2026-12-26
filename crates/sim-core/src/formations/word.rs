//! Whom the leader's word reaches (ADR 0018 §5): the men in his command area, and through them the
//! men beside them. A low-initiative man out of the leader's own earshot follows his neighbours as
//! long as a chain of them, each within a voice of the next, runs back to the leader.
//!
//! Invariant: reads only the squad's own members. No RNG.

use super::GroupFormationState;
use crate::{
    command,
    morale::noise::effective_voice_range,
    types::{Initiative, Point},
    unit::Unit,
};

/// Marks in `led` the members of `g` the word of the man at `leader` reaches. Only squads with
/// low-initiative men need it. `queue` is scratch.
pub(super) fn pass(
    g: &GroupFormationState,
    units: &[Unit],
    leader: usize,
    queue: &mut Vec<usize>,
    led: &mut [bool],
) {
    let low = |&i: &usize| units[i].doctrine.initiative == Initiative::Low;
    if !g.members.iter().any(low) {
        return;
    }
    led[leader] = true;
    queue.clear();
    queue.push(leader);
    while let Some(from) = queue.pop() {
        for &i in &g.members {
            if led[i] {
                continue;
            }
            let hears = if from == leader {
                command::hears(&units[i], &units[leader])
            } else {
                let at = |j: usize| -> Point { units[j].nav.position };
                at(i).distance(at(from)) <= effective_voice_range(&units[i], &units[from]) + 1e-9
            };
            if hears {
                led[i] = true;
                if units[i].is_combat_effective() {
                    queue.push(i);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "word_tests.rs"]
mod tests;
