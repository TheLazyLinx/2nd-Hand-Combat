//! Synchronized squad volley coordination (`FireDiscipline::Volley`, ADR 0018 §4).
//!
//! Runs once per tick before `item_actions::select` for groups containing `Volley`-disciplined
//! members. Zero work and zero RNG for `AtWill` or ungrouped battles.
//!
//! Volleys keep the squad's sustained cadence (ADR 0018 §4 amendment): after a volley the next
//! cannot open before the mean sustained cycle of the members' rifles (bolt cycle plus reload
//! time per round) has passed, so a deep magazine buys no burst and men reload between volleys.

use crate::{
    aim::{self, AimContext},
    definitions::{weapon_spec, Reload, WeaponSpec, STEP},
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

// Provisional constants (ADR 0018 §4).
pub(crate) const VOLLEY_READY_FRACTION: f64 = 0.60;
pub(crate) const VOLLEY_MIN_SHOOTERS: usize = 2;
pub(crate) const VOLLEY_MAX_HOLD_SECONDS: f64 = 5.0;
pub(crate) const VOLLEY_WINDOW_SECONDS: f64 = 0.40;
pub(crate) const VOLLEY_RIPPLE_MOD: u32 = 6;
pub(crate) const LOW_INIT_SELF_DEFENSE_RANGE_M: f64 = 150.0;
pub(crate) const LOW_INIT_COOLDOWN_MULTIPLIER: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VolleyState {
    Holding {
        first_ready_tick: Option<u32>,
        /// Tick the last volley opened; the next waits for the squad's sustained cycle.
        last_opened_tick: Option<u32>,
    },
    WindowOpen {
        opened_tick: u32,
        until_tick: u32,
    },
}

impl Default for VolleyState {
    fn default() -> Self {
        Self::Holding {
            first_ready_tick: None,
            last_opened_tick: None,
        }
    }
}

/// Seconds per round a rifle sustains: bolt cycle plus its reload time spread over each round.
pub(crate) fn sustained_cycle_seconds(weapon: &WeaponSpec) -> f64 {
    let reload_per_round = weapon.magazine.map_or(0.0, |m| match m.reload {
        Reload::PerRound {
            seconds,
            setup_seconds,
        } => seconds + setup_seconds / f64::from(m.capacity.max(1)),
        Reload::Clip {
            rounds, seconds, ..
        } => seconds / f64::from(rounds.max(1)),
    });
    weapon.cooldown + reload_per_round
}

impl VolleyState {
    #[inline]
    pub(crate) fn is_active(self, tick: u32) -> bool {
        matches!(self, Self::WindowOpen { until_tick, .. } if tick <= until_tick)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FirePermission {
    /// Normal fire allowed (`AtWill`, ungrouped, or active volley ripple tick).
    #[default]
    Allow,
    /// Soldier holds fire while squad accumulates a synchronized volley or awaits its ripple tick.
    HoldVolley,
    /// Leader absent/Pinned/out-of-voice under `Initiative::Low`: 150 m self-defence, 1.5x cooldown.
    DegradedSelfDefense,
}

#[inline]
fn can_member_attack_now(u: &Unit) -> bool {
    if !u.is_combat_effective() || crate::melee::blade_out(u) || u.melee.contact {
        return false;
    }
    if u.combat.beaten_zone_order.is_some()
        && u.combat.behavior == Behavior::Searching
        && (u.nav.goal.is_none() || u.doctrine.fire_while_moving)
    {
        return true;
    }
    match u.combat.behavior {
        Behavior::Engaging | Behavior::Defending => true,
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating => {
            u.doctrine.fire_while_moving
        }
        Behavior::Pinned => u.nav.goal.is_none() || u.doctrine.fire_while_moving,
        _ => false,
    }
}

#[inline]
fn member_has_target(
    idx: usize,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    observed: &[Sighting],
    tick: u32,
) -> bool {
    let u = &units[idx];
    let Some((entry_id, weapon_id)) = u.inventory.held_weapon_entry() else {
        return false;
    };
    if !u.combat.weapon_ready(entry_id) {
        return false;
    }
    let weapon = weapon_spec(weapon_id);
    if !crate::magazine::can_fire(u, entry_id, weapon) {
        return false;
    }
    let moving_mult = if matches!(
        u.combat.behavior,
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating
    ) {
        weapon.moving_fire_multiplier * u.def.moving_fire_multiplier
    } else {
        1.0
    };
    let can_direct = matches!(
        u.combat.behavior,
        Behavior::Engaging
            | Behavior::Defending
            | Behavior::Advancing
            | Behavior::FallingBack
            | Behavior::Investigating
            | Behavior::Pinned
    );
    aim::select_fire(
        &AimContext {
            unit_idx: idx,
            unit: u,
            units,
            spatial,
            terrain,
            tick,
            observed,
        },
        weapon,
        moving_mult,
        can_direct,
        false,
    )
    .is_some()
}

/// Evaluates one group's volley cadence and populates `out_permissions` for its `Volley` members.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_group(
    members: &[usize],
    leader_idx: Option<usize>,
    reorganizing: bool,
    state: &mut VolleyState,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    observations: &[Vec<Sighting>],
    rng: &mut u64,
    tick: u32,
    in_voice_scratch: &mut Vec<usize>,
    out_permissions: &mut [FirePermission],
    compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
) {
    let any_volley = members
        .iter()
        .any(|&idx| units[idx].doctrine.fire_discipline == FireDiscipline::Volley);
    if !any_volley {
        *state = VolleyState::default();
        return;
    }

    // Reorganization pauses synchronized volleys while permitting individual self-defence (ADR 0018 §6).
    if reorganizing {
        *state = VolleyState::default();
        return;
    }

    // A Pinned NCO behind cover can still direct volleys within voice range; only a dead,
    // incapacitated, broken, or out-of-voice leader triggers `DegradedSelfDefense`.
    let active_leader = leader_idx.filter(|&lidx| units[lidx].is_combat_effective());

    let Some(lidx) = active_leader else {
        *state = VolleyState::default();
        for &idx in members {
            let u = &units[idx];
            if u.doctrine.fire_discipline == FireDiscipline::Volley
                && u.doctrine.initiative == Initiative::Low
            {
                out_permissions[idx] = FirePermission::DegradedSelfDefense;
            }
        }
        return;
    };

    let leader = &units[lidx];
    in_voice_scratch.clear();
    let mut eligible_present = 0usize;
    let mut ready_count = 0usize;
    let (mut cycle_sum, mut cycle_n) = (0.0, 0u32);

    for &idx in members {
        let u = &units[idx];
        if u.doctrine.fire_discipline != FireDiscipline::Volley || !u.is_combat_effective() {
            continue;
        }
        let voice = crate::morale::noise::effective_voice_range(u, leader);
        let in_voice = idx == lidx || u.nav.position.distance(leader.nav.position) <= voice + 1e-9;
        if !in_voice {
            if u.doctrine.initiative == Initiative::Low {
                out_permissions[idx] = FirePermission::DegradedSelfDefense;
            }
            continue;
        }
        in_voice_scratch.push(idx);
        if let Some(weapon) = u.inventory.held_weapon_spec() {
            cycle_sum += sustained_cycle_seconds(weapon);
            cycle_n += 1;
        }
        if can_member_attack_now(u) && u.has_weapon_ammo() {
            let has_target =
                member_has_target(idx, units, spatial, terrain, &observations[idx], tick);
            // A Pinned soldier ducked blind behind cover cannot see over the wall; exclude them
            // from the ready denominator so standing squadmates do not stall for 5 s per volley.
            let pinned_without_target = u.morale.as_ref().is_some_and(|m| m.pinned) && !has_target;
            if !pinned_without_target {
                eligible_present += 1;
            }
            if has_target {
                ready_count += 1;
            }
        }
    }

    let window_ticks = (VOLLEY_WINDOW_SECONDS / STEP).round().max(1.0) as u32;
    let max_hold_ticks = (VOLLEY_MAX_HOLD_SECONDS / STEP).round().max(1.0) as u32;

    let cadence_ticks = if cycle_n == 0 {
        0
    } else {
        (cycle_sum / f64::from(cycle_n) / STEP).round() as u32
    };

    if let VolleyState::WindowOpen {
        opened_tick,
        until_tick,
    } = *state
    {
        if tick > until_tick {
            *state = VolleyState::Holding {
                first_ready_tick: None,
                last_opened_tick: Some(opened_tick),
            };
        }
    }

    if let VolleyState::Holding {
        first_ready_tick,
        last_opened_tick,
    } = *state
    {
        let on_cadence = last_opened_tick.is_none_or(|t| tick >= t.saturating_add(cadence_ticks));
        let needed = ((eligible_present as f64 * VOLLEY_READY_FRACTION).ceil() as usize)
            .max(VOLLEY_MIN_SHOOTERS)
            .min(eligible_present.max(1));
        let next_first = if ready_count == 0 {
            None
        } else {
            Some(first_ready_tick.unwrap_or(tick))
        };
        let timed_out = next_first.is_some_and(|t0| tick.saturating_sub(t0) >= max_hold_ticks);
        if on_cadence && ready_count > 0 && (ready_count >= needed || timed_out) {
            *state = VolleyState::WindowOpen {
                opened_tick: tick,
                until_tick: tick.saturating_add(window_ticks.saturating_sub(1)),
            };
        } else {
            *state = VolleyState::Holding {
                first_ready_tick: next_first,
                last_opened_tick,
            };
        }
    }

    match *state {
        VolleyState::Holding { .. } => {
            let break_prob = crate::orders::compliance::broke_discipline_tick_prob();
            for &idx in in_voice_scratch.iter() {
                out_permissions[idx] = FirePermission::HoldVolley;
                // Active disobedience: `BrokeFireDiscipline` (ADR 0024 §4, Q2):
                // Shaken or Pinned (`suppression >= 40`) waiting on a volley window with a directly
                // visible hostile `<= 40 m` rolls `25%/s` to pop an unauthorized early shot.
                let u = &units[idx];
                if can_member_attack_now(u)
                    && u.has_weapon_ammo()
                    && u.morale
                        .as_ref()
                        .is_some_and(crate::orders::compliance::may_break_fire_discipline)
                    && observations[idx].first().is_some_and(|s| {
                        u.nav.position.distance(s.position)
                            <= crate::orders::compliance::BROKE_DISCIPLINE_ENEMY_RANGE_M + 1e-9
                    })
                    && u.inventory.held_weapon_entry().is_some_and(|(eid, wid)| {
                        u.combat.weapon_ready(eid)
                            && crate::magazine::can_fire(u, eid, weapon_spec(wid))
                    })
                    && crate::dispersion::next_uniform(rng) < break_prob
                {
                    out_permissions[idx] = FirePermission::Allow;
                    compliance_out.push((idx, ComplianceEventKind::BrokeFireDiscipline));
                }
            }
        }
        VolleyState::WindowOpen { opened_tick, .. } => {
            for &idx in in_voice_scratch.iter() {
                let ripple =
                    opened_tick.saturating_add(units[idx].placement.id % VOLLEY_RIPPLE_MOD);
                if tick < ripple {
                    out_permissions[idx] = FirePermission::HoldVolley;
                } else {
                    out_permissions[idx] = FirePermission::Allow;
                }
            }
        }
    }
}
