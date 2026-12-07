//! Per-unit tick phases. Periodic per-unit work (tactical decisions, far-sight refreshes, threat
//! replans) runs when `tick + phase(id)` is a multiple of its interval, so units spread across the
//! window instead of all acting on the same tick.
//!
//! Invariant: every periodic per-unit schedule goes through `phase`. Changing it changes battle
//! outcomes (and fingerprints), so it lives in exactly one place.

use crate::definitions::TacticsSpec;

/// Coprime phase multiplier: interleaves consecutive faction IDs across 10/20-tick windows so
/// placing faction 0 then faction 1 never grants one side an early volley.
#[inline]
pub(crate) fn phase(id: u32) -> u32 {
    id.wrapping_mul(7)
}

/// True when unit `id`'s periodic work with period `interval` ticks is due on `tick`.
#[inline]
pub(crate) fn due(id: u32, tick: u32, interval: u32) -> bool {
    tick.wrapping_add(phase(id)).is_multiple_of(interval)
}

/// First decisions (and route plans) spread over the quiet cadence window (option F): `true`
/// while this soldier's first decision is still deferred.
pub(crate) fn first_decision_deferred(tactics: &TacticsSpec, id: u32, tick: u32) -> bool {
    let window = tactics.quiet_decision_interval_ticks;
    tactics.stagger_first_decision && tick <= window && !due(id, tick, window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::STANDARD_TACTICS;

    #[test]
    fn consecutive_ids_spread_over_a_window_once_each() {
        for interval in [10, 20] {
            let mut first_due: Vec<u32> = (0..interval)
                .map(|id| (0..interval).find(|&t| due(id, t, interval)).unwrap())
                .collect();
            // Each ID is due exactly once per window, and no two IDs share a tick.
            for id in 0..interval {
                assert_eq!((0..interval).filter(|&t| due(id, t, interval)).count(), 1);
            }
            first_due.sort_unstable();
            first_due.dedup();
            assert_eq!(first_due.len(), interval as usize);
        }
    }

    #[test]
    fn first_decision_defers_only_inside_the_first_window() {
        let tactics = STANDARD_TACTICS;
        assert!(tactics.stagger_first_decision);
        let window = tactics.quiet_decision_interval_ticks;
        let id = 3;
        let deferred: Vec<u32> = (0..=window)
            .filter(|&t| first_decision_deferred(&tactics, id, t))
            .collect();
        assert_eq!(
            deferred.len() as u32,
            window,
            "due on exactly one tick of the window"
        );
        assert!(!first_decision_deferred(&tactics, id, window + 1));
        let unstaggered = TacticsSpec {
            stagger_first_decision: false,
            ..tactics
        };
        assert!(!first_decision_deferred(&unstaggered, id, 0));
    }
}
