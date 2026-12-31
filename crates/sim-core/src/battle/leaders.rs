//! Every man who has led each squad in a battle, in turn (#312): the one who led it in, and each who
//! took over since. The reports after the battle name those of them who were lost.
//!
//! Invariants:
//! - A leader is the man his squad follows (`FormationSystem::leaders`), as its cue shows him.
//! - It only reads the men, so keeping it never changes how a battle plays out.
//! - A man is listed once for a squad, when he first leads it.

use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(crate) struct LeaderLog(BTreeMap<u32, Vec<u32>>);

impl LeaderLog {
    /// Notes `leaders`, the leader of each squad now by `(group, man)`.
    pub(crate) fn note(&mut self, leaders: impl Iterator<Item = (u32, u32)>) {
        for (group, man) in leaders {
            let led = self.0.entry(group).or_default();
            if !led.contains(&man) {
                led.push(man);
            }
        }
    }

    /// Who has led `group`, in turn; empty if nobody has.
    pub(crate) fn of(&self, group: u32) -> &[u32] {
        self.0.get(&group).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
#[path = "leaders_tests.rs"]
mod tests;
