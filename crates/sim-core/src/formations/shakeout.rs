//! One-shot autonomous `Column -> SkirmishLine` deployment on direct contact (ADR 0018).

use super::{slots, GroupFormationState};
use crate::{definitions::STEP, perception::Sighting, types::*, unit::Unit};

/// Shakes `g` out of its column once its leader, on patrol, sees an enemy in engagement range.
pub(super) fn on_contact(
    g: &mut GroupFormationState,
    units: &mut [Unit],
    leader_idx: usize,
    leader_sees: &[Sighting],
    tick: u32,
) {
    let leader = &units[leader_idx];
    if g.active_formation != Formation::Column
        || g.auto_deployed
        || leader.doctrine.mission != Mission::Patrol
        || !leader_sees.first().is_some_and(|s| {
            leader.nav.position.distance(s.position) <= leader.effective_engagement_distance()
        })
    {
        return;
    }
    let dur = slots::column_shakeout_seconds(g.members.len()) * leader.doctrine.deployment_inertia;
    g.active_formation = Formation::SkirmishLine;
    g.auto_deployed = true;
    if dur > 0.0 {
        let ticks = (dur / STEP).round() as u32;
        g.reorg_until_tick = g.reorg_until_tick.max(tick.saturating_add(ticks));
    }
    for &idx in &g.members {
        units[idx].needs_decision = true;
    }
}
