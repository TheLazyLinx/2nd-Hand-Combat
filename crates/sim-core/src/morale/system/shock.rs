//! Charge shock checks (ADR 0015 §9).
//!
//! - Defender test: a morale-enabled unit that sees (`Seen` only) a charging hostile within
//!   `shock_range` tests at most once per `shock_check_interval_seconds`; failure breaks it. One
//!   steady and supported enough to be sure of holding always holds, however often he is tested.
//! - Attacker test: a charging unit shocked by a friendly casualty tests, steadied by its spec's
//!   `charge_steadiness` (ADR 0032 §5); failure sends it to ground (pinned).
//!
//! Invariant: rolls use the battle RNG in unit-index order and only when a test applies, so
//! battles without charges draw nothing extra. Charging behaviour is read only from currently
//! seen hostiles (visible state), never from reported or unseen units.

use super::{inputs::Inputs, MoraleSystem};
use crate::{
    definitions::{MELEE, STEP},
    dispersion,
    morale::Band,
    types::Behavior,
    unit::Unit,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shock {
    #[default]
    None,
    /// A defender test was rolled and passed.
    Held,
    /// Defender failed: breaks.
    Broke,
    /// Charging attacker failed: goes to ground.
    GoToGround,
}

impl MoraleSystem {
    pub(super) fn shock_test(
        &self,
        i: usize,
        units: &[Unit],
        inp: &Inputs,
        tick: u32,
        seen: Option<&Vec<crate::perception::Sighting>>,
        rng: &mut u64,
    ) -> Shock {
        let u = &units[i];
        let Some(m) = u.morale.as_ref() else {
            return Shock::None;
        };
        if m.band == Band::Broken || m.surrendered {
            return Shock::None;
        }
        let spec = m.spec;
        let leader = if inp.leader_present {
            MELEE.shock_leader_bonus
        } else {
            0.0
        };
        let base = m.morale / 100.0 - m.suppression / 200.0;

        if u.combat.behavior == Behavior::Charging {
            if !m.pending_casualty {
                return Shock::None;
            }
            let go_on = (base + leader + spec.charge_steadiness)
                .clamp(MELEE.shock_min_probability, MELEE.shock_max_go_on);
            return if dispersion::next_uniform(rng) < go_on {
                Shock::None
            } else {
                Shock::GoToGround
            };
        }

        let pos = u.nav.position;
        let chargers = seen.map_or(0, |list| {
            list.iter()
                .filter(|s| {
                    s.fresh
                        && units[s.index].combat.behavior == Behavior::Charging
                        && s.position.distance(pos) <= spec.shock_range
                })
                .count()
        });
        if chargers == 0 {
            return Shock::None;
        }
        let interval = (MELEE.shock_check_interval_seconds / STEP).round() as u32;
        if m.last_shock_tick
            .is_some_and(|last| tick.saturating_sub(last) < interval)
        {
            return Shock::None;
        }
        let cover = if inp.in_cover {
            MELEE.shock_cover_bonus
        } else {
            0.0
        };
        let numbers = (inp.allies as f64 - chargers as f64)
            .clamp(-MELEE.shock_numbers_cap, MELEE.shock_numbers_cap);
        let hold = base + leader + cover + MELEE.shock_numbers_per_unit * numbers
            - MELEE.shock_discipline_weight * (spec.discipline - 1.0);
        if dispersion::next_uniform(rng) < hold.max(MELEE.shock_min_probability) {
            Shock::Held
        } else {
            Shock::Broke
        }
    }
}

#[cfg(test)]
#[path = "shock_tests.rs"]
mod tests;
