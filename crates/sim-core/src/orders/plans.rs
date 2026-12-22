//! Mutating per-tick `OrderSystem` stages: stepping group standing plans and Officer Mode
//! orders, waking units whose order hesitation has ended, and tracking the commander's follow
//! target (ADR 0021, ADR 0024). Completed plan steps are reported to waiting squads after the
//! plans step (`coordination.rs`, ADR 0024 §2a). Read-only directive resolution and snapshots live in `view.rs`.

use super::{
    contingency, hierarchy,
    queue::{self, OrderSubjects},
    transport, CommanderSelfState, OrderSystem,
};
use crate::{
    definitions::STEP, formations::FormationSystem, objectives::ObjectiveSystem, terrain::Terrain,
    types::*, unit::Unit,
};

impl OrderSystem {
    pub(super) fn step_group_plans(
        &mut self,
        scenario: &Scenario,
        subj: &mut OrderSubjects<'_>,
        terrain: Terrain<'_>,
        objectives: &ObjectiveSystem,
    ) {
        let tick = subj.tick;
        let officer_mode = self.enabled();
        let player_faction = self.config.as_ref().map(|c| c.player_faction);
        let cmd_idx = self.active_commander_idx(subj.units);
        let mut fired_events: Vec<(u32, String)> = Vec::new();
        for plan in &mut self.group_orders {
            if plan.cancelled {
                continue;
            }
            let subtree = crate::groups::group_subtree_ids(&scenario.groups, plan.group_id);
            contingency::update_group_trackers(
                plan,
                scenario,
                subj.units,
                &subtree,
                cmd_idx,
                officer_mode,
                tick,
            );
            if let Some(branch_idx) = contingency::evaluate_trigger(
                plan,
                scenario,
                subj.units,
                &subtree,
                objectives,
                subj.mounts,
                tick,
            ) {
                let branch = plan.contingencies[branch_idx].clone();
                plan.contingency_fired = true;
                plan.active_branch = Some(branch.label.clone());
                queue::install_steps(
                    plan,
                    branch.steps,
                    scenario,
                    &subtree,
                    &mut self.unit_overrides,
                    subj,
                );
                fired_events.push((plan.group_id, branch.label));
            } else {
                queue::step_progression(
                    plan,
                    scenario,
                    &subtree,
                    &mut self.unit_overrides,
                    subj,
                    terrain,
                    objectives,
                );
            }
        }
        self.pass_on_step_completions(scenario, subj.units, tick);
        self.group_orders.retain(|g| !g.cancelled);
        for (group_id, label) in fired_events {
            let ev = ContingencyEvent {
                tick,
                group_id,
                label,
            };
            self.events.push_contingency(ev.clone());
            if player_faction
                .is_some_and(|pf| scenario.group(group_id).is_some_and(|g| g.faction == pf))
            {
                let sender =
                    hierarchy::combat_effective_group_leader(scenario, subj.units, group_id)
                        .and_then(|id| {
                            subj.units
                                .binary_search_by_key(&id, |u| u.placement.id)
                                .ok()
                        })
                        .map(|i| &subj.units[i]);
                let cmd = cmd_idx.map(|i| &subj.units[i]);
                self.intel
                    .queue_contingency_report(ev, sender, cmd, terrain, tick);
                self.intel
                    .friendly
                    .send_word(&crate::groups::group_subtree_ids(
                        &scenario.groups,
                        group_id,
                    ));
            }
        }
    }

    /// Asks shaken soldiers for a decision on the tick their hesitation ends, in the ordered group and
    /// in every squad under it.
    pub(super) fn wake_finished_hesitations(
        &self,
        scenario: &Scenario,
        units: &mut [Unit],
        tick: u32,
    ) {
        let hesitation_ticks = (transport::SHAKEN_ORDER_HESITATION_SECONDS / STEP).round() as u32;
        for (idx, ov) in self.unit_overrides.iter().enumerate() {
            if let Some(o) = ov {
                if o.delivered_tick.saturating_add(hesitation_ticks) == tick {
                    units[idx].needs_decision = true;
                }
            }
        }
        for g in &self.group_orders {
            if g.maneuver.is_some() && g.delivered_tick.saturating_add(hesitation_ticks) == tick {
                let subtree = crate::groups::group_subtree_ids(&scenario.groups, g.group_id);
                for u in units.iter_mut() {
                    if u.placement.group.is_some_and(|id| subtree.contains(&id))
                        && u.is_combat_effective()
                    {
                        u.needs_decision = true;
                    }
                }
            }
        }
    }

    pub(super) fn update_commander_follow(
        &mut self,
        scenario: &Scenario,
        units: &mut [Unit],
        terrain: Terrain<'_>,
        formations: &FormationSystem,
    ) {
        let CommanderSelfState::Follow {
            group_id,
            distance_m,
            target_point: prev_target,
            ..
        } = self.commander_self
        else {
            return;
        };
        let Some(cmd_idx) = self.active_commander_idx(units) else {
            return;
        };
        let next_pt = hierarchy::combat_effective_group_leader(scenario, units, group_id)
            .and_then(|leader_id| {
                units
                    .binary_search_by_key(&leader_id, |u| u.placement.id)
                    .ok()
            })
            .filter(|&lidx| lidx != cmd_idx)
            .map(|lidx| {
                let goal_heading = units[lidx].nav.goal.and_then(|g| {
                    let dx = g.x - units[lidx].nav.position.x;
                    let dy = g.y - units[lidx].nav.position.y;
                    let len = dx.hypot(dy);
                    (len > 1.0).then_some((dx / len, dy / len))
                });
                let heading = goal_heading
                    .or_else(|| formations.group_heading(group_id))
                    .unwrap_or_else(|| {
                        match scenario
                            .faction(units[lidx].placement.faction)
                            .map(|f| f.patrol_direction)
                            .unwrap_or_default()
                        {
                            PatrolDirection::Forward => (1.0, 0.0),
                            PatrolDirection::Reverse => (-1.0, 0.0),
                        }
                    });
                crate::formations::project_clear(
                    terrain,
                    Point {
                        x: units[lidx].nav.position.x - heading.0 * distance_m,
                        y: units[lidx].nav.position.y - heading.1 * distance_m,
                    },
                )
            });
        if let CommanderSelfState::Follow {
            ref mut target_point,
            ..
        } = self.commander_self
        {
            *target_point = next_pt;
        }
        if let Some(pt) = next_pt {
            if prev_target.is_none_or(|prev| {
                prev.distance(pt) > crate::definitions::TUNING.orders.follow_retarget_m
            }) {
                units[cmd_idx].needs_decision = true;
            }
        }
    }
}
