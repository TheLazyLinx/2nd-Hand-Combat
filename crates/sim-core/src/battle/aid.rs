//! Idle men go to comrades who lie bleeding near them (ADR 0023, amended 26 December 2026).
//!
//! Invariants:
//! - One helper per wounded man, the nearest who is free to go; he keeps his patient until the man
//!   is seen to or something calls him away.
//! - Leaders, gun crews, men under orders and squads on the move do not go, so no plan waits for a
//!   helper.
//! - Runs before the tick's decisions, in unit-index order of the wounded. No RNG.

use super::Battle;
use crate::{
    decisions::Decision,
    map::sweep_clear_t,
    morale,
    types::*,
    unit::Unit,
    wounds::aid::{self, COMRADE_AID_DISTANCE_M},
};

impl Battle {
    /// Sends the nearest free man to each comrade who lies bleeding within reach of a short walk.
    pub(super) fn send_helpers(&mut self) {
        let before: Vec<Option<usize>> = (self.units.iter_mut())
            .map(|u| u.combat.aiding.take())
            .collect();
        for patient in 0..self.units.len() {
            let treated = |u: &Unit| {
                u.combat
                    .dressing
                    .is_some_and(|d| d.patient == Some(patient))
            };
            if !aid::needs_help(&self.units[patient]) || self.units.iter().any(treated) {
                continue;
            }
            let helper = self.helper_for(patient, &before);
            if let Some(helper) = helper {
                self.units[helper].combat.aiding = Some(patient);
            }
        }
    }

    fn helper_for(&self, patient: usize, before: &[Option<usize>]) -> Option<usize> {
        let fallen = &self.units[patient];
        let mut near: Vec<(bool, f64, usize)> = Vec::new();
        self.spatial.query_ally_radius(
            fallen.nav.position,
            COMRADE_AID_DISTANCE_M,
            fallen.placement.faction,
            |entry| {
                let distance = entry.position.distance(fallen.nav.position);
                let on_his_way = before[entry.index()] == Some(patient);
                if distance <= COMRADE_AID_DISTANCE_M
                    && !is_hostile(entry.faction, fallen.placement.faction)
                {
                    near.push((!on_his_way, distance, entry.index()));
                }
            },
        );
        near.sort_by(|a, b| {
            (a.0.cmp(&b.0))
                .then(a.1.total_cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        near.into_iter()
            .map(|(.., i)| i)
            .find(|&i| i != patient && self.can_go(i, patient, before[i]))
    }

    /// Whether soldier `i` may leave what he is doing for `patient`. `before` is the comrade he
    /// was already on his way to.
    fn can_go(&self, i: usize, patient: usize, before: Option<usize>) -> bool {
        let (u, fallen) = (&self.units[i], &self.units[patient]);
        let elsewhere = before.is_some_and(|p| p != patient && aid::needs_help(&self.units[p]));
        if u.combat.aiding.is_some()
            || elsewhere
            || !aid::free_to_help(u, &self.pre_observations[i], self.tick)
            || aid::dressing_for(u, fallen).is_none()
            || morale::stays_where_rallied(u)
            || self.mounts.is_crewing(i)
            || self.morale.leads(u)
        {
            return false;
        }
        let terrain = self.terrain.view(&self.scenario.map);
        let ordered = self
            .orders
            .directive(i, &self.units, &self.scenario, terrain)
            .is_some();
        let formation = self
            .formations
            .directive(i, &self.units, ordered, self.tick);
        let squad_waits =
            formation.is_none_or(|f| !(f.hold_in_place || f.leader_charging || f.leader_moving));
        // He sets off only from a halt; one already on his way walks on.
        let halted = matches!(u.combat.behavior, Behavior::Defending | Behavior::Searching)
            && u.nav.goal.is_none();
        let on_his_way = before == Some(patient) && can_leave(&u.combat.behavior);
        squad_waits
            && !ordered
            && (halted || on_his_way)
            && sweep_clear_t(terrain, u.nav.position, fallen.nav.position)
    }

    /// What soldier `i` does about the comrade he was sent to, in place of `decision`; the enemy
    /// and his own flight come first.
    pub(super) fn go_to_comrade(&self, i: usize, decision: Decision) -> Decision {
        let u = &self.units[i];
        let Some(patient) = u.combat.aiding else {
            return decision;
        };
        if !can_leave(&decision.behavior) {
            return decision;
        }
        let to = self.units[patient].nav.position;
        let there = u.nav.position.distance(to) <= aid::reach(u);
        let behavior = match (u.perception.primary(), there) {
            (None, _) => Behavior::Searching,
            (Some(_), true) => Behavior::Defending,
            (Some(_), false) => Behavior::Advancing,
        };
        let patrol = decision.patrol_index;
        if there {
            Decision::hold(behavior, None, patrol)
        } else {
            Decision::move_to(behavior, to, None, patrol, None)
        }
    }
}

/// Neither fighting, falling back nor charging.
fn can_leave(behavior: &Behavior) -> bool {
    matches!(
        behavior,
        Behavior::Defending | Behavior::Searching | Behavior::Advancing | Behavior::Investigating
    )
}
