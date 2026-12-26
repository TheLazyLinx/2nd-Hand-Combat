//! The last grenades of a man whose rifle is empty (ADR 0018, amendment of 26 December 2026).

use super::Battle;
use crate::types::*;

impl Battle {
    /// A man withdrawing only because his rifle is empty, who keeps his grenades for that moment
    /// (`GrenadePolicy::EmptyRifleOnly`), throws them at an enemy in reach before he goes. On the
    /// move he could not, and he would be out of reach within a second.
    pub(super) fn throws_before_leaving(&self, i: usize) -> bool {
        let unit = &self.units[i];
        unit.doctrine.grenades.policy == GrenadePolicy::EmptyRifleOnly
            && unit.withdrawing()
            && !unit.is_low_hp()
            && crate::consumables::select_grenade_target(
                unit,
                &self.units,
                &self.spatial,
                self.terrain.view(&self.scenario.map),
                &self.pre_observations[i],
            )
            .is_some()
    }
}
