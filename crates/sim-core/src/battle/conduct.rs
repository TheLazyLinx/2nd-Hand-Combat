//! What every soldier is doing this tick, for offline analysis (`sim-bench conduct1914`).
//!
//! Invariants:
//! - Read-only: it copies state the simulation already holds, so a battle plays out exactly as it
//!   does unwatched.
//! - It reports facts, never the simulation's own verdicts (such as "this is a lull"), so the
//!   report can show a rule that is wrong. It is omniscient, never serialized and never shown to
//!   a viewer.

use super::Battle;
use crate::types::{Behavior, Point, Stance};

/// A field dressing in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DressingRecord {
    /// He is seeing to a comrade, not to his own wound.
    pub comrade: bool,
    /// Tick the dressing is done, if nothing interrupts it.
    pub done_tick: u32,
}

/// One soldier at the end of a tick.
#[derive(Clone, Debug, PartialEq)]
pub struct ConductRecord {
    pub unit_id: u32,
    pub faction: u32,
    pub position: Point,
    pub behavior: Behavior,
    pub stance: Stance,
    /// On his feet, present and not a prisoner: he may move and act.
    pub able: bool,
    pub broken: bool,
    /// Changed position this tick.
    pub moved: bool,
    /// Rounds he has fired so far.
    pub shots: u32,
    /// Tick he last saw or was hit by an enemy; `0` before the first.
    pub last_contact: u32,
    /// Feels incoming fire.
    pub suppressed: bool,
    /// Working the bolt, reloading, bandaging or changing weapon.
    pub hands_busy: bool,
    /// Dug his rifle pit this tick.
    pub digging: bool,
    pub dressing: Option<DressingRecord>,
}

impl Battle {
    /// Replaces `out` with one record per soldier, in ID order.
    pub fn conduct(&self, out: &mut Vec<ConductRecord>) {
        out.clear();
        out.extend(
            self.units
                .iter()
                .zip(&self.moved)
                .map(|(u, &moved)| ConductRecord {
                    unit_id: u.placement.id,
                    faction: u.placement.faction,
                    position: u.nav.position,
                    behavior: u.combat.behavior.clone(),
                    stance: u.morale.as_ref().map_or(Stance::Standing, |m| m.stance),
                    able: u.can_act(),
                    broken: u.is_broken(),
                    moved,
                    shots: u.combat.shots,
                    last_contact: u.perception.last_contact,
                    suppressed: u.morale.as_ref().is_some_and(|m| m.suppression > 0.0),
                    hands_busy: !u.combat.attack_ready(),
                    digging: u.combat.digging.is_some(),
                    dressing: u.combat.dressing.map(|d| DressingRecord {
                        comrade: d.patient.is_some(),
                        done_tick: d.done_tick,
                    }),
                }),
        );
    }
}
