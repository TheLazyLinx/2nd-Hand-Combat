//! How men get their nerve back (ADR 0014 §6, amendment of 24 December 2026): Broken men rally on a
//! leader, and Shaken men of a worn-down section become Wary.
//!
//! - A Broken man is steadied by any unbroken leader of his side within earshot, since his own has
//!   usually run too. Clear of the enemy, he stops running and recovers beside that leader until he
//!   rallies.
//! - His section's losses (`attrition.rs`) do not keep him from rallying, but he comes back
//!   fragile: he has only `rally_morale`, and every man lost from then on wears him down further.
//!   While Shaken he stays where he rallied (`gate::stay_where_rallied`).
//! - A man whose section's losses keep him from ever being Steady again becomes Wary once he has
//!   recovered all that they let him.
//! - The break between two linked battles is quiet enough for all of it (`calm`, #238).
//!
//! Invariants: reads friendly state and his own only. No RNG.

use super::{attrition, inputs::Inputs, MoraleSystem};
use crate::{
    morale::{Band, MoraleState},
    unit::Unit,
};

/// How near his ceiling a Shaken man must be to have recovered all he can.
const CALMED_MARGIN: f64 = 1.0;

impl MoraleSystem {
    /// Whether man `i` is within earshot of an unbroken leader of his side, his own or another's.
    pub(super) fn hears_a_leader(&self, i: usize, units: &[Unit]) -> bool {
        let u = &units[i];
        self.leaders.iter().filter_map(|g| g.leader).any(|id| {
            units
                .binary_search_by_key(&id, |x| x.placement.id)
                .is_ok_and(|k| {
                    let l = &units[k];
                    k != i
                        && l.placement.faction == u.placement.faction
                        && l.is_combat_effective()
                        && crate::command::hears(u, l)
                })
        })
    }
}

impl MoraleSystem {
    /// The men of `faction` who can still fight have had all the quiet they need: each has recovered
    /// what his section's losses let him, as he would in battle, only later.
    pub(crate) fn calm(&self, units: &mut [Unit], faction: u32) {
        for u in units.iter_mut().filter(|u| u.placement.faction == faction) {
            let share = self.attrition.share_fallen(u.placement.group);
            let id = u.placement.id;
            let Some(m) = u.morale.as_mut().filter(|m| m.band != Band::Broken) else {
                continue;
            };
            let ceiling = ceiling(m, id, share, true);
            let most = ceiling.map_or(m.spec.base_morale, |c| c.min(m.spec.base_morale));
            m.morale = m.morale.max(most);
            if m.morale >= m.spec.shaken_recover {
                m.band = Band::Steady;
            } else if m.band == Band::Shaken && calmed(m, ceiling, true) {
                m.band = Band::Wary;
            }
            if m.band != Band::Shaken {
                m.rallied = None;
            }
        }
    }
}

/// A Broken man clear of the enemy, with a leader to steady him: he stops running.
pub(super) fn heeds_leader(m: &MoraleState, inp: &Inputs) -> bool {
    m.band == Band::Broken
        && inp.leader_present
        && inp.quiet
        && m.suppression < m.spec.recovery_suppression_max
}

/// The most morale man `id` can have with `share` of his section fallen; `None` when losses do not
/// limit it. A Broken man can always get back `rally_morale`; once rallied, the losses since then
/// lower that.
pub(super) fn ceiling(m: &MoraleState, id: u32, share: f64, led: bool) -> Option<f64> {
    let worn = attrition::ceiling(m.spec, id, share, led)?;
    let base = m.spec.base_morale;
    let since = if m.band == Band::Broken {
        Some(0.0)
    } else {
        m.rallied.map(|r| share - r.share_fallen)
    };
    let rallied = since.map_or(0.0, |lost| {
        let left = attrition::ceiling(m.spec, id, lost, led).unwrap_or(base);
        m.spec.rally_morale - (base - left)
    });
    Some(worn.max(rallied))
}

/// A Shaken man, out of contact and out of fire, has recovered all that his section's losses let
/// him, short of Steady. A section worn as low as `rally_morale` stays Shaken.
pub(super) fn calmed(m: &MoraleState, ceiling: Option<f64>, quiet: bool) -> bool {
    quiet
        && m.suppression < m.spec.recovery_suppression_max
        && ceiling
            .is_some_and(|most| most > m.spec.rally_morale && m.morale >= most - CALMED_MARGIN)
}

/// A Wary man slips back as far below his ceiling as a Steady man falls short of `shaken_recover`
/// when he is Shaken.
pub(super) fn shaken_again(m: &MoraleState, ceiling: Option<f64>) -> bool {
    let slip = m.spec.shaken_recover - m.spec.shaken_below;
    ceiling.is_none_or(|most| most <= m.spec.rally_morale || m.morale < most - slip)
}
