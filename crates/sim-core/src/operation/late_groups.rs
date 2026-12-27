//! The enemy of the second battle grows with the time the first one takes (#239).

use crate::{definitions::STEP, types::*};
use serde::{Deserialize, Serialize};

/// How long the first battle may take before the enemy is any stronger. Provisional, as is
/// `INTERVAL_SECONDS`: the trials in #244 tried fixed strengths, not the steps between them.
const GRACE_SECONDS: f64 = 180.0;
/// How much longer brings each further group.
const INTERVAL_SECONDS: f64 = 30.0;

/// Enemy groups that join the second battle one by one, in this order, the longer the first takes:
/// one for every full 30 seconds beyond the third minute. Each brings the groups under it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct LateGroups(pub Vec<u32>);

impl LateGroups {
    /// Those that stay away after a first battle of `ticks`.
    pub(super) fn absent_after(&self, ticks: u32) -> &[u32] {
        let whole = |seconds: f64| (seconds / STEP).round() as u32;
        let beyond = ticks.saturating_sub(whole(GRACE_SECONDS));
        let come = (beyond / whole(INTERVAL_SECONDS)) as usize;
        &self.0[come.min(self.0.len())..]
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
