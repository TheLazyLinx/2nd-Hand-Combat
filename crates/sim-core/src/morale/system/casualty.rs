//! Friendly casualty shock with a loss threshold (ADR 0014 §4, amended 29 November 2026).
//!
//! A soldier notices a friendly casualty when it falls within voice range, or within both
//! spotting range and `casualty_notice_radius` with a clear line of sight. Noticed losses
//! accumulate in `recent_losses`, which halves every `casualty_half_life_seconds`. While recent
//! losses stay at or below `casualty_threshold` of the soldier's local strength (friends within
//! notice reach plus recent losses), each loss costs the light `casualty_shock`; every loss past
//! the threshold costs `casualty_surge_shock`. A few men falling in a full line is absorbed; a
//! tenth and then another tenth within seconds is not. A comrade breaking costs `break_shock`
//! and counts as half a loss toward the threshold. A fallen leader counts double, and their
//! group takes `leader_loss_shock`. That happens once: a leader who broke and later falls or gives
//! up counts then as any other man, unless he rallied in between.
//!
//! With `casualty_notice_group_only` (1914) sight notice and local strength count only the
//! soldier's own group beyond voice range: a man in a skirmish line watches his own section.
//!
//! Invariants: reads only friendly units and terrain; draws no RNG. A spec whose surge shock
//! equals its light shock (the test spec) reproduces the original per-casualty rule.

use super::MoraleSystem;
use crate::{map, spatial::SpatialGrid, terrain::Terrain, types::Point, unit::Unit};

#[derive(Clone, Copy)]
pub(super) enum CasualtyKind {
    Killed,
    Broke,
}

#[derive(Clone, Copy)]
pub(super) struct Casualty {
    pub idx: usize,
    pub position: Point,
    pub kind: CasualtyKind,
    /// Captured before `refresh_leaders` so a surrendering/fleeing acting leader still triggers
    /// `leader_loss_shock` and double notice weight on the next stage.
    pub was_leader: bool,
}

/// Weight of a comrade breaking toward the recent-loss threshold.
const BREAK_LOSS_WEIGHT: f64 = 0.5;

/// Distance within which `observer` can notice a casualty at all.
#[inline]
pub(super) fn notice_reach(observer: &Unit) -> Option<f64> {
    let m = observer.morale.as_ref()?;
    Some(
        observer.def.voice_range.max(
            observer
                .def
                .spotting_range
                .min(m.spec.casualty_notice_radius),
        ),
    )
}

impl MoraleSystem {
    pub(super) fn notice_casualty(
        &mut self,
        units: &mut [Unit],
        spatial: &SpatialGrid,
        terrain: Terrain<'_>,
        c: Casualty,
    ) {
        let victim = &units[c.idx];
        let faction = victim.placement.faction;
        let group = victim.placement.group;
        let was_leader = c.was_leader && !std::mem::replace(&mut self.leader_mourned[c.idx], true);
        let target_height = victim.body().target_heights()[1];
        self.hits.clear();
        let hits = &mut self.hits;
        spatial.query_ally_radius(c.position, self.notice_radius, faction, |entry| {
            let j = entry.index();
            if j == c.idx || entry.faction != faction {
                return;
            }
            let observer = &units[j];
            let Some(m) = observer.morale.as_ref() else {
                return;
            };
            if !observer.can_act() {
                return;
            }
            let d = entry.position.distance(c.position);
            let heard = d <= observer.def.voice_range;
            let comrade = !m.spec.casualty_notice_group_only || observer.placement.group == group;
            let saw = !heard
                && comrade
                && d <= observer
                    .def
                    .spotting_range
                    .min(m.spec.casualty_notice_radius)
                && map::visible_t(
                    terrain,
                    entry.position,
                    c.position,
                    observer.body().eye_height(),
                    target_height,
                );
            if heard || saw {
                hits.push((j, if was_leader { 2.0 } else { 1.0 }));
            }
        });
        for &(j, weight) in &self.hits {
            if let Some(m) = units[j].morale.as_mut() {
                match c.kind {
                    CasualtyKind::Killed => m.pending_noticed += weight,
                    CasualtyKind::Broke => {
                        m.pending_loss += weight * m.spec.break_shock;
                        m.recent_losses += weight * BREAK_LOSS_WEIGHT;
                    }
                }
                m.pending_casualty = true;
            }
        }
        if was_leader {
            for (j, u) in units.iter_mut().enumerate() {
                if j == c.idx || u.placement.group != group || !u.can_act() {
                    continue;
                }
                if let Some(m) = u.morale.as_mut() {
                    m.pending_loss += m.spec.leader_loss_shock;
                }
            }
        }
    }

    /// Converts this stage's noticed losses into morale loss, light up to the threshold and
    /// surging past it.
    pub(super) fn resolve_noticed_losses(&self, units: &mut [Unit], spatial: &SpatialGrid) {
        for i in 0..units.len() {
            let noticed = units[i].morale.as_ref().map_or(0.0, |m| m.pending_noticed);
            if noticed <= 0.0 {
                continue;
            }
            let Some(reach) = notice_reach(&units[i]) else {
                continue;
            };
            let pos = units[i].nav.position;
            let faction = units[i].placement.faction;
            let group = units[i].placement.group;
            let voice = units[i].def.voice_range;
            let group_only = units[i]
                .morale
                .as_ref()
                .is_some_and(|m| m.spec.casualty_notice_group_only);
            let mut nearby = 0usize;
            spatial.query_ally_radius(pos, reach, faction, |entry| {
                let j = entry.index();
                let d = entry.position.distance(pos);
                // Local strength follows the notice rule: voice range, or own group within reach.
                let counted = d <= voice || !group_only || units[j].placement.group == group;
                if j != i
                    && entry.faction == faction
                    && d <= reach
                    && counted
                    && units[j].is_combat_effective()
                {
                    nearby += 1;
                }
            });
            let Some(m) = units[i].morale.as_mut() else {
                continue;
            };
            let spec = m.spec;
            let before = m.recent_losses;
            let after = before + noticed;
            let strength = nearby as f64 + after;
            let light = noticed.min((spec.casualty_threshold * strength - before).max(0.0));
            let surge = noticed - light;
            m.pending_loss += light * spec.casualty_shock + surge * spec.casualty_surge_shock;
            m.recent_losses = after;
            m.pending_noticed = 0.0;
        }
    }
}
