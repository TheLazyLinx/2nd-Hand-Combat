//! Leader-timed squad volleys (`FireDiscipline::Volley`; ADR 0026 §6, which supersedes the
//! ADR 0018 §4 volley cadence).
//!
//! The leader paces the volleys from his training and from what he sees at the target, not from
//! his men's readiness. Fire orders come `drill + aim + 1.0 s` apart: `drill` is the drill
//! cadence common to 1914 line infantry (2.7 s; owner decision, 7 December 2026, amending ADR 0026
//! §6, which used the slowest rifle's cycle), and `aim` is the squad's tempo on the target (zero
//! for soldiers without an aiming skill). Each rifle keeps its own cycle for readiness and at will. A new target needs a 2.0 s command (0.8 s to
//! repeat), scaled by the leader's stress and the din around him. It lengthens that one interval
//! only when the command and aim do not fit, and only once between two orders, however often his men's
//! targets duck. While nobody shows, he keeps an order he has worked out for as long as a rifleman
//! holds his aim, and gives it when one shows again. At the order the men fire with the 0.40 s ripple.
//! A man not ready (cycling, reloading, not yet lined up) holds for the next order, or, with
//! probability `(1 − drill)(1 + suppression / 100)`, breaks step and fires once on his own.
//!
//! Runs once per tick before `item_actions::select`. Zero work and zero RNG for `AtWill` or
//! ungrouped battles; the battle RNG is drawn only for unready men at an order, and for the
//! ADR 0024 `BrokeFireDiscipline` roll while holding.

use super::volley_target::leader_target;
use crate::{
    aim::{
        self,
        timing::{self, AimKey},
        AimContext,
    },
    definitions::{weapon_spec, STEP},
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
    world::WorldView,
};

// Provisional constants (ADR 0018 §4, ADR 0026 §6).
pub(crate) const VOLLEY_WINDOW_SECONDS: f64 = 0.40;
pub(crate) const VOLLEY_RIPPLE_MOD: u32 = 6;
/// The drill cadence: the time the leader allows to open the action and chamber a round, the same
/// for every rifle (ADR 0026 §6 amendment). A rifle slower than this still makes the order, as the
/// margin and the aim come after it; a man not ready holds or breaks step.
pub(crate) const VOLLEY_DRILL_CYCLE_SECONDS: f64 = 2.7;
/// Margin in the drill interval after opening the action, loading, and aiming.
pub(crate) const VOLLEY_MARGIN_SECONDS: f64 = 1.0;
/// Command for a new target and range, and to repeat on the same target.
pub(crate) const VOLLEY_NEW_TARGET_COMMAND_SECONDS: f64 = 2.0;
pub(crate) const VOLLEY_REPEAT_COMMAND_SECONDS: f64 = 0.8;
/// Share of the leader's suppression that slows his commands (at 100 suppression: ×1.5).
const COMMAND_SUPPRESSION_FACTOR: f64 = 0.5;
pub(crate) const LOW_INIT_SELF_DEFENSE_RANGE_M: f64 = 150.0;
pub(crate) const LOW_INIT_COOLDOWN_MULTIPLIER: f64 = 1.5;

/// One squad's volley timing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct VolleyState {
    /// What the leader has commanded fire on.
    target: Option<AimKey>,
    /// Tick of the next fire order, once the leader has worked it out.
    next_order_tick: Option<u32>,
    /// A new target has already lengthened the interval running now.
    lengthened: bool,
    /// Tick the squad last had something to fire at.
    last_target_tick: u32,
    /// Tick of the last fire order: its window and ripple run from it.
    last_order_tick: Option<u32>,
    /// Men who broke step at the last order, with their shot count then: each may fire once on
    /// his own before he is back with the squad.
    out_of_step: Vec<(usize, u32)>,
}

impl VolleyState {
    #[inline]
    pub(crate) fn is_active(&self, tick: u32) -> bool {
        self.last_order_tick
            .is_some_and(|t| tick >= t && tick < t + window_ticks())
    }
}

#[inline]
fn window_ticks() -> u32 {
    (VOLLEY_WINDOW_SECONDS / STEP).round().max(1.0) as u32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FirePermission {
    /// Normal fire allowed (`AtWill`, ungrouped, or out of step with the volley).
    #[default]
    Allow,
    /// Soldier holds fire for the next fire order; an aim-skilled soldier lines up and aims.
    HoldVolley,
    /// The volley's fire order: an aim-skilled soldier fires as soon as he is lined up, without
    /// waiting out his tempo's aim (ADR 0026 §6); others fire as under `Allow`.
    FireOnCommand,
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
        && (!u.en_route() || u.doctrine.fire_while_moving)
    {
        return true;
    }
    match u.combat.behavior {
        Behavior::Engaging | Behavior::Defending => true,
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating => {
            u.doctrine.fire_while_moving
        }
        Behavior::Pinned => !u.en_route() || u.doctrine.fire_while_moving,
        _ => false,
    }
}

/// Weapon cycled, loaded, and (with an aiming skill) lined up: he can fire on the order. A man
/// whose aim has lapsed has to line up again first (`AimState::current`).
fn member_ready(u: &Unit, tick: u32) -> bool {
    let Some((entry_id, weapon_id)) = u.inventory.held_weapon_entry() else {
        return false;
    };
    u.combat.weapon_ready(entry_id)
        && crate::magazine::can_fire(u, entry_id, weapon_spec(weapon_id))
        && (u.def.aim.is_none()
            || (u.combat.aim.current(tick).is_some() && tick >= u.combat.aim.aim_from_tick))
}

/// Whether the member has something to fire at, regardless of his weapon's readiness. A man holding
/// his aim on someone who has just gone out of sight still has (ADR 0026 §1).
fn member_has_target(
    idx: usize,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    observed: &[Sighting],
    tick: u32,
) -> bool {
    let u = &units[idx];
    let Some(weapon) = u.inventory.held_weapon_spec() else {
        return false;
    };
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
    let choice = aim::select_fire_with_compliance(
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
    );
    choice.target.is_some() || choice.holding
}

/// The leader's command time: slower under suppression and when the din drowns his voice.
fn command_seconds(leader: &Unit, new_target: bool) -> f64 {
    let base = if new_target {
        VOLLEY_NEW_TARGET_COMMAND_SECONDS
    } else {
        VOLLEY_REPEAT_COMMAND_SECONDS
    };
    let suppression = leader.morale.as_ref().map_or(0.0, |m| m.suppression);
    let voice = leader.def.voice_range.max(1e-6);
    let heard = crate::morale::noise::attenuated_voice_range(voice, leader.local_noise).max(1e-6);
    base * (1.0 + COMMAND_SUPPRESSION_FACTOR * suppression / 100.0) * (voice / heard)
}

/// Probability that a man unready at the order breaks step (ADR 0026 §6, provisional).
pub(crate) fn break_step_probability(u: &Unit) -> f64 {
    let suppression = u.morale.as_ref().map_or(0.0, |m| m.suppression);
    ((1.0 - u.def.drill.clamp(0.0, 1.0)) * (1.0 + suppression / 100.0)).min(1.0)
}

/// Evaluates one group's volley timing and populates `out_permissions` for its `Volley` members.
pub(super) fn step_group(
    group: &mut super::GroupFormationState,
    world: WorldView<'_>,
    observations: &[Vec<Sighting>],
    rng: &mut u64,
    in_voice_scratch: &mut Vec<usize>,
    out_permissions: &mut [FirePermission],
    compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
) {
    let (units, spatial, terrain, tick) = (world.units, world.spatial, world.terrain, world.tick);
    let leader_idx = group.combat_effective_leader(units);
    let reorganizing = tick < group.reorg_until_tick;
    let members = &group.members[..];
    let state = &mut group.volley;
    let any_volley = members
        .iter()
        .any(|&idx| units[idx].doctrine.fire_discipline == FireDiscipline::Volley);
    // Reorganization pauses volleys while permitting individual self-defence (ADR 0018 §6).
    if !any_volley || reorganizing {
        *state = VolleyState::default();
        return;
    }

    // A Pinned NCO behind cover can still direct volleys within voice range; only a dead,
    // incapacitated, broken, or out-of-voice leader triggers `DegradedSelfDefense`.
    let Some(lidx) = leader_idx.filter(|&lidx| units[lidx].is_combat_effective()) else {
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
    }

    let target = leader_target(lidx, in_voice_scratch, units, observations, state.target);
    match target {
        None => {
            let hold = timing::seconds_to_ticks(aim::AIM_HOLD_SECONDS);
            if tick.saturating_sub(state.last_target_tick) > hold {
                state.target = None;
                state.next_order_tick = None;
            }
        }
        Some((key, aim)) => {
            let new_target = state.target != Some(key);
            let command = command_seconds(leader, new_target);
            let earliest = tick + timing::seconds_to_ticks(command + aim);
            match state.next_order_tick {
                None => {
                    let drill = timing::seconds_to_ticks(
                        VOLLEY_DRILL_CYCLE_SECONDS + aim + VOLLEY_MARGIN_SECONDS,
                    );
                    // The drill interval runs from the last order; a command that does not fit in
                    // it lengthens that one interval.
                    state.next_order_tick = Some(
                        state
                            .last_order_tick
                            .map_or(earliest, |last| (last + drill).max(earliest)),
                    );
                    state.lengthened = false;
                }
                // Men who bob up behind cover change his target all the time: he shifts the squad
                // once, then gives the order he has.
                Some(due) if new_target && !state.lengthened => {
                    state.next_order_tick = Some(due.max(earliest));
                    state.lengthened = true;
                }
                Some(_) => {}
            }
            state.target = Some(key);
            state.last_target_tick = tick;
        }
    }

    if target.is_some() && state.next_order_tick.is_some_and(|t| tick >= t) {
        state.last_order_tick = Some(tick);
        state.next_order_tick = None;
        state.out_of_step.clear();
        for &idx in in_voice_scratch.iter() {
            let u = &units[idx];
            if !can_member_attack_now(u)
                || !u.has_weapon_ammo()
                || member_ready(u, tick)
                || !member_has_target(idx, units, spatial, terrain, &observations[idx], tick)
            {
                continue;
            }
            if crate::dispersion::next_uniform(rng) < break_step_probability(u) {
                state.out_of_step.push((idx, u.combat.shots));
                compliance_out.push((idx, ComplianceEventKind::BrokeFireDiscipline));
            }
        }
    }
    // A man out of step is back with the squad once he has fired his own shot.
    state
        .out_of_step
        .retain(|&(idx, shots)| units[idx].combat.shots == shots);

    let order = state.last_order_tick.filter(|_| state.is_active(tick));
    let break_prob = crate::orders::compliance::broke_discipline_tick_prob();
    for &idx in in_voice_scratch.iter() {
        let u = &units[idx];
        if state.out_of_step.iter().any(|&(i, _)| i == idx) {
            out_permissions[idx] = FirePermission::Allow;
            continue;
        }
        if let Some(opened) = order {
            let ripple = opened.saturating_add(u.placement.id % VOLLEY_RIPPLE_MOD);
            out_permissions[idx] = if tick < ripple {
                FirePermission::HoldVolley
            } else {
                FirePermission::FireOnCommand
            };
            continue;
        }
        out_permissions[idx] = FirePermission::HoldVolley;
        // Active disobedience: `BrokeFireDiscipline` (ADR 0024 §4, Q2): Shaken or Pinned
        // (`suppression >= 40`) waiting on a volley with a directly visible hostile `<= 40 m`
        // rolls `25%/s` to pop an unauthorized early shot.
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
                u.combat.weapon_ready(eid) && crate::magazine::can_fire(u, eid, weapon_spec(wid))
            })
            && crate::dispersion::next_uniform(rng) < break_prob
        {
            out_permissions[idx] = FirePermission::Allow;
            compliance_out.push((idx, ComplianceEventKind::BrokeFireDiscipline));
        }
    }
}
