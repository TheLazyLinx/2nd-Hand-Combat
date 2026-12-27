//! Whether an operation goes on after its first battle, and if not, why (#239).
//!
//! It goes on when the side won and holds every objective, or drove the enemy off, and still has
//! somebody to go on with. Ownership is read from the battle itself, not from what a viewer knows.

use crate::{battle::EngagementRecord, types::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts-export",
    derive(ts_rs::TS),
    ts(tag = "kind", rename_all = "camelCase")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Verdict {
    GoesOn {
        /// Whether the side held every objective when the battle ended. If not, the enemy was driven
        /// off first, and its men take the position over in the break.
        secured: bool,
    },
    Ends {
        reason: EndReason,
    },
}

/// Why there is no second battle: the first of these that applies.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    /// The player stopped the first battle.
    Stopped,
    /// Nobody won it.
    Drawn,
    Lost,
    /// Won, but with the enemy still there and an objective not held.
    NotSecured,
    /// Officer Mode: nobody is left to command.
    NoCommander,
    /// No man fit to fight is in a squad, only in a command group or on his own.
    NoSquad,
}

/// The verdict on a battle that was fought to its end, for `faction`. `officer` in Officer Mode.
pub(super) fn judge(record: &EngagementRecord, faction: u32, officer: bool) -> Verdict {
    let result = record.result();
    let owners = &record.zone_owners;
    let secured = !owners.is_empty() && owners.iter().all(|&(_, o)| o == Some(faction));
    let drove_off = matches!(
        result.reason,
        ResultReason::Rout | ResultReason::Elimination
    );
    let reason = match result.winner {
        None => EndReason::Drawn,
        Some(winner) if winner != faction => EndReason::Lost,
        Some(_) if !(secured || drove_off) => EndReason::NotSecured,
        Some(_) if officer && record.commander.is_none() => EndReason::NoCommander,
        Some(_) if !has_squad(record, faction) => EndReason::NoSquad,
        Some(_) => return Verdict::GoesOn { secured },
    };
    Verdict::Ends { reason }
}

/// Whether some squad, a group with no groups under it, has a fit man.
fn has_squad(record: &EngagementRecord, faction: u32) -> bool {
    let commands = |id: u32| record.groups.iter().any(|g| g.parent == Some(id));
    (record.squads().iter())
        .any(|s| s.faction == faction && s.fit > 0 && s.group.is_some_and(|g| !commands(g)))
}

#[cfg(test)]
#[path = "verdict_tests.rs"]
mod tests;
