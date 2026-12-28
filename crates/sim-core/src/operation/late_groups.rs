//! The enemy of the second battle grows with the time the first one takes (#239).

use crate::{definitions::STEP, types::*};
use serde::{Deserialize, Serialize};

/// How long the first battle may take before the enemy is any stronger, and after how long all its
/// late groups are there. Provisional: #244 has the trials behind them.
const GRACE_SECONDS: f64 = 180.0;
const FULL_SECONDS: f64 = 300.0;

/// Enemy groups that join the second battle one by one, in this order, the longer the first takes:
/// evenly spread from 3 minutes to 5. Each brings the groups under it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct LateGroups(pub Vec<u32>);

impl LateGroups {
    /// Those that stay away after a first battle of `ticks`.
    pub(super) fn absent_after(&self, ticks: u32) -> &[u32] {
        let whole = |seconds: f64| (seconds / STEP).round() as usize;
        let (grace, full) = (whole(GRACE_SECONDS), whole(FULL_SECONDS));
        let beyond = (ticks as usize).clamp(grace, full) - grace;
        &self.0[self.0.len() * beyond / (full - grace)..]
    }

    /// Each is a group of `second`, listed once, and not of `faction`, whose men carry over.
    pub(super) fn check(&self, second: &Scenario, faction: u32) -> Result<(), String> {
        for (i, &id) in self.0.iter().enumerate() {
            let enemy = |g: &&GroupDefinition| g.id == id && g.faction != faction;
            if self.0[..i].contains(&id) || !second.groups.iter().any(|g| enemy(&g)) {
                return Err(format!(
                    "Late group #{id} must be an enemy group of the second battle, listed once."
                ));
            }
        }
        Ok(())
    }
}
