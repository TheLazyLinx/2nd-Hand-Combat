//! A section wears down as its men fall (ADR 0014 §4, amendment of 23 December 2026). Casualty
//! shock (`casualty.rs`) fades within seconds, so a section that lost its men one by one fought
//! to the last. Every man lost now lowers the morale his comrades can still have, for good, until
//! they break.
//!
//! Invariants:
//! - Counts only a man's own section: its dead and incapacitated, against its strength at the
//!   start. Men who ran or surrendered do not count, not even if they fall afterwards; seeing them
//!   go is `break_shock`.
//! - A squad that fights on after a regroup keeps the strength it had before the first battle and
//!   part of the losses (`restore`), so `fallen` need not be whole.
//! - A group smaller than `MIN_STRENGTH`, a command group for instance, does not wear down.
//! - Differences between men come from their IDs. No RNG.

use crate::{definitions::MoraleSpec, morale::id_spread, unit::Unit};

/// Smallest group whose losses wear it down.
const MIN_STRENGTH: u32 = 4;

#[derive(Clone, Copy, Debug)]
struct Section {
    group: u32,
    strength: u32,
    fallen: f64,
}

/// Strength and losses of every section, sorted by group ID.
#[derive(Debug, Default)]
pub(super) struct Attrition(Vec<Section>);

impl Attrition {
    pub(super) fn new(units: &[Unit]) -> Self {
        let mut sections: Vec<Section> = Vec::new();
        for group in units.iter().filter_map(|u| u.placement.group) {
            match sections.binary_search_by_key(&group, |s| s.group) {
                Ok(i) => sections[i].strength += 1,
                Err(i) => sections.insert(
                    i,
                    Section {
                        group,
                        strength: 1,
                        fallen: 0.0,
                    },
                ),
            }
        }
        Self(sections)
    }

    /// Gives `group` the strength and losses it brings from an earlier battle.
    pub(super) fn restore(&mut self, group: u32, strength: u32, fallen: f64) {
        if let Some(i) = self.find(group) {
            (self.0[i].strength, self.0[i].fallen) = (strength, fallen);
        }
    }

    /// A man of `group` who had not broken died or was put out of the fight.
    pub(super) fn record_fallen(&mut self, group: Option<u32>) {
        if let Some(i) = group.and_then(|g| self.find(g)) {
            self.0[i].fallen += 1.0;
        }
    }

    /// Share of `group` that has fallen.
    pub(super) fn share_fallen(&self, group: Option<u32>) -> f64 {
        group
            .and_then(|g| self.find(g))
            .map(|i| self.0[i])
            .filter(|s| s.strength >= MIN_STRENGTH)
            .map_or(0.0, |s| s.fallen / f64::from(s.strength))
    }

    fn find(&self, group: u32) -> Option<usize> {
        self.0.binary_search_by_key(&group, |s| s.group).ok()
    }
}

/// The most morale soldier `id` can have with `share` of his section fallen, or `None` when
/// losses do not limit it. It falls evenly from `base_morale` and reaches `broken_below` at the
/// share he can bear: `attrition_break_share`, give or take `attrition_break_spread`, and more
/// with his leader by him.
pub(super) fn ceiling(spec: &MoraleSpec, id: u32, share: f64, led: bool) -> Option<f64> {
    if share <= 0.0 || spec.attrition_break_share <= 0.0 {
        return None;
    }
    const STEPS: u32 = 1000;
    let nerve = 2.0 * f64::from(id_spread(id, STEPS)) / f64::from(STEPS) - 1.0;
    let leader = if led {
        spec.attrition_leader_share
    } else {
        0.0
    };
    let bears = spec.attrition_break_share + nerve * spec.attrition_break_spread + leader;
    Some((spec.base_morale - (spec.base_morale - spec.broken_below) * share / bears).max(0.0))
}

#[cfg(test)]
#[path = "attrition_tests.rs"]
mod tests;
