//! Word of the player's squads breaking, rallying or giving themselves up, for the Officer Mode
//! event log (#318).
//!
//! Invariants:
//! - Only the player's own squads: the log says nothing of the enemy's nerve.
//! - A squad's state is read from its men as the roster reads it (`squad-status.ts`): broken when
//!   at least half of those still on the field are broken, surrendered when every man it has left
//!   there has given himself up.
//! - Under Commander POV the word reaches the commander by voice or runner, from the squad's
//!   leader or whoever of it is left (`DelayedEventQueue`).
//! - After a line for a squad, the log says nothing more of it for `QUIET_SECONDS`; then, if it
//!   holds up otherwise than the last line said, one line says how it is now. A squad that wavers
//!   about half broken does not fill the log, and the log never leaves it as it no longer is.
//! - It only reads the men, and draws no RNG.

use super::OrderSystem;
use crate::{definitions::STEP, terrain::Terrain, types::*, unit::Unit};

/// How long after a line for a squad the log waits before it says anything more of it.
const QUIET_SECONDS: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nerve {
    Holding,
    Broken,
    Surrendered,
}

/// How squad `group` holds up now; `None` when it has nobody left on the field.
fn nerve(units: &[Unit], group: u32) -> Option<Nerve> {
    let (mut present, mut taken, mut broken) = (0, 0, 0);
    for u in (units.iter()).filter(|u| u.placement.group == Some(group) && u.is_present()) {
        present += 1;
        if !u.can_act() {
            taken += 1;
        } else if u.is_broken() {
            broken += 1;
        }
    }
    if present == 0 {
        return None;
    }
    let standing = present - taken;
    Some(if standing == 0 {
        Nerve::Surrendered
    } else if broken * 2 >= standing {
        Nerve::Broken
    } else {
        Nerve::Holding
    })
}

/// What the log last said of one of the player's squads, and until when it waits to say more.
#[derive(Clone, Copy, Debug)]
struct Told {
    group_id: u32,
    nerve: Nerve,
    quiet_until: u32,
}

/// What the log last said of each of the player's squads.
#[derive(Default)]
pub(super) struct SquadNerve(Vec<Told>);

impl SquadNerve {
    pub(super) fn new(scenario: &Scenario, units: &[Unit], faction: u32) -> Self {
        let own = scenario.groups.iter().filter(|g| g.faction == faction);
        let told = |id: u32| Told {
            group_id: id,
            nerve: nerve(units, id).unwrap_or(Nerve::Holding),
            quiet_until: 0,
        };
        Self(own.map(|g| told(g.id)).collect())
    }

    /// The squads that hold up otherwise than the log last said and are not in their quiet time,
    /// in group order.
    fn changes(&mut self, units: &[Unit], tick: u32) -> Vec<SquadNerveEvent> {
        let quiet = (QUIET_SECONDS / STEP).round() as u32;
        let mut events = Vec::new();
        for told in &mut self.0 {
            let Some(now) = nerve(units, told.group_id) else {
                continue;
            };
            if now == told.nerve || tick < told.quiet_until {
                continue;
            }
            let kind = match (told.nerve, now) {
                (Nerve::Holding, Nerve::Broken) => Some(SquadNerveKind::Broke),
                (Nerve::Broken, Nerve::Holding) => Some(SquadNerveKind::Rallied),
                (Nerve::Holding | Nerve::Broken, Nerve::Surrendered) => {
                    Some(SquadNerveKind::Surrendered)
                }
                _ => None,
            };
            told.nerve = now;
            let Some(kind) = kind else {
                continue;
            };
            told.quiet_until = tick.saturating_add(quiet);
            events.push(SquadNerveEvent {
                tick,
                group_id: told.group_id,
                kind,
            });
        }
        events
    }
}

impl OrderSystem {
    /// Logs the player's squads that broke, rallied or surrendered this tick, and sends the word to
    /// the commander.
    pub(super) fn note_squad_nerve(
        &mut self,
        scenario: &Scenario,
        units: &[Unit],
        terrain: Terrain<'_>,
        tick: u32,
    ) {
        let commander = self.active_commander_idx(units).map(|i| &units[i]);
        for event in self.nerve.changes(units, tick) {
            self.events.push_squad_nerve(event);
            let group = event.group_id;
            let sender = crate::groups::acting_leader(&scenario.groups, units, group)
                .or_else(|| {
                    let mut left = (units.iter())
                        .filter(|u| u.placement.group == Some(group) && u.is_present());
                    left.next().map(|u| u.placement.id)
                })
                .and_then(|id| units.binary_search_by_key(&id, |u| u.placement.id).ok())
                .map(|i| &units[i]);
            self.intel
                .queue_squad_nerve_report(event, sender, commander, terrain, tick);
        }
    }
}

#[cfg(test)]
#[path = "squad_nerve_tests.rs"]
mod tests;
