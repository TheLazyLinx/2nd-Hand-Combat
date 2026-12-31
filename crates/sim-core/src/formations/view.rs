//! Presentation-only formation cues for viewers (ADR 0018, ADR 0011): one `GroupSnapshot` per
//! group the viewer may see.
//!
//! Invariant: read-only; never leaks an enemy group's formation under fog. `ViewerFrame::groups`
//! swaps in the last reported cue of a squad out of the Officer Mode commander's sight.

use super::{FormationSystem, GroupFormationState};
use crate::{types::*, unit::Unit};

impl FormationSystem {
    /// Presentation-only group cues filtered for `viewer` (never leaks enemy formations under fog).
    pub(crate) fn group_snapshots_for_viewer(
        &self,
        viewer: &Viewer,
        units: &[Unit],
        tick: u32,
    ) -> Vec<GroupSnapshot> {
        if self.groups.is_empty() {
            return Vec::new();
        }
        let allowed = match viewer {
            Viewer::Group { group_id } => Some(crate::groups::subtree_ids(
                self.groups.iter().map(|g| (g.group_id, g.parent_id)),
                *group_id,
            )),
            _ => None,
        };
        self.groups
            .iter()
            .filter(|g| match viewer {
                Viewer::AllSeeing => true,
                Viewer::Faction { faction_id } => g.faction == *faction_id,
                Viewer::Group { .. } => allowed.as_ref().is_some_and(|s| s.contains(&g.group_id)),
                Viewer::Commander { unit_id } => units
                    .binary_search_by_key(unit_id, |u| u.placement.id)
                    .ok()
                    .is_some_and(|idx| units[idx].placement.faction == g.faction),
            })
            .map(|g| cue_of(g, units, tick))
            .collect()
    }

    /// Each group's leader now, the man it follows, by `(group, man)`.
    pub(crate) fn leaders<'a>(
        &'a self,
        units: &'a [Unit],
    ) -> impl Iterator<Item = (u32, u32)> + 'a {
        (self.groups.iter()).filter_map(|g| {
            let leader = g.combat_effective_leader(units)?;
            Some((g.group_id, units[leader].placement.id))
        })
    }

    /// Group `group_id`'s cue as it stands now, whoever may see it.
    pub(crate) fn cue(&self, group_id: u32, units: &[Unit], tick: u32) -> Option<GroupSnapshot> {
        self.groups
            .iter()
            .find(|g| g.group_id == group_id)
            .map(|g| cue_of(g, units, tick))
    }
}

fn cue_of(g: &GroupFormationState, units: &[Unit], tick: u32) -> GroupSnapshot {
    GroupSnapshot {
        group_id: g.group_id,
        formation: g.active_formation,
        heading_rad: g.heading.1.atan2(g.heading.0),
        leader_id: g
            .combat_effective_leader(units)
            .map(|idx| units[idx].placement.id),
        led_by: Vec::new(),
        reorganizing: tick < g.reorg_until_tick,
        volley_active: g.volley.is_active(tick),
    }
}
