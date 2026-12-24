//! Close-combat action choice (ADR 0015 §4, ADR 0017 §3), called from `item_actions::select`:
//! what a soldier in melee contact or charging does this tick.
//!
//! Invariants:
//! - Pure selection: reads unit and terrain state, never mutates it, draws no RNG.
//! - A soldier in contact fires point-blank through normal ballistics when a round is ready,
//!   otherwise strikes, also while he would be working the bolt; a man whose enemy outreaches him
//!   shoots, or with no round loaded steps in until he can strike. A charging soldier only draws a
//!   blade or fixes a bayonet.

use crate::{
    aim::AimTarget, definitions::weapon_spec, item_actions::Action, map, terrain::Terrain,
    types::BayonetPolicy, unit::Unit,
};

/// How far inside his own reach a man steps to get at an enemy who outreaches him.
const STEP_IN_MARGIN_M: f64 = 0.1;

/// In melee contact: point-blank fire at the opponent through normal ballistics when a round is
/// ready, otherwise a strike when the strike cooldown allows (ADR 0015 §4). No other actions.
pub(crate) fn contact_action(
    u: &Unit,
    units: &[Unit],
    terrain: Terrain<'_>,
    tick: u32,
) -> Option<Action> {
    let opponent_id = u.melee.opponent.or(u.melee.outreached_by)?;
    let j = units
        .binary_search_by_key(&opponent_id, |x| x.placement.id)
        .ok()?;
    let target = &units[j];
    let mut round_ready = false;
    if let Some((entry_id, weapon_id)) = u.inventory.held_weapon_entry() {
        let weapon = weapon_spec(weapon_id);
        round_ready = !super::blade_out(u) && crate::magazine::can_fire(u, entry_id, weapon);
        if round_ready && u.combat.weapon_ready(entry_id) {
            if let Some(aim_height) = map::shot_aim_height_t(
                terrain,
                u.nav.position,
                target.nav.position,
                u.body(),
                target.body(),
                tick < target.combat.revealed_until,
            ) {
                return Some(Action::Fire {
                    entry_id,
                    target: AimTarget::Unit {
                        target_idx: j,
                        aim_pos: target.nav.position,
                        body: target.body(),
                        fresh: true,
                        aim_height,
                        exposed: 1.0,
                        range_error: 0.0,
                        in_view_since: 0,
                    },
                    moving_multiplier: 1.0,
                    weapon,
                    degraded_self_defense: false,
                    // Point-blank: no time to aim (ADR 0026 applies to aimed fire only).
                    aim_seconds: None,
                });
            }
        }
    }
    // No round loaded: draw a carried blade if doctrine allows (ADR 0017 §3).
    if !round_ready && !super::blade_out(u) && super::wants_cold_steel(u) {
        if let Some(blade) = super::carried_blade(u) {
            return u.combat.attack_ready().then_some(Action::DrawBlade(blade));
        }
    }
    let can_strike = super::melee_spec(u, tick).is_some();
    let hands_free = u.combat.attack_ready() || u.combat.only_cycling();
    if !can_strike || !hands_free {
        return None;
    }
    if u.melee.opponent.is_none() {
        return if round_ready || u.en_route() {
            None
        } else {
            step_in(u, target, terrain, tick)
        };
    }
    (u.melee.strike_cooldown == 0).then_some(Action::Strike {
        target_idx: j,
        free: false,
    })
}

/// The step that brings `target` within the reach of `u`, unless something stands in the way.
fn step_in(u: &Unit, target: &Unit, terrain: Terrain<'_>, tick: u32) -> Option<Action> {
    let (from, at) = (u.nav.position, target.nav.position);
    let apart = from.distance(at);
    let within = super::reach(u, tick)? + u.def.body_radius + target.def.body_radius;
    let step = apart - (within - STEP_IN_MARGIN_M);
    if step <= 0.0 || step >= apart {
        return None;
    }
    let to = map::point(from, at, step / apart);
    map::travel_time_t(terrain, from, to, u.def.speed)
        .map(|_| Action::StepAside { to, holding: false })
}

/// Charging soldiers only fix a bayonet (doctrine `onCharge`); they neither fire nor use items.
pub(crate) fn charge_action(u: &Unit) -> Option<Action> {
    if u.doctrine.bayonet != BayonetPolicy::OnCharge || !u.combat.attack_ready() {
        return None;
    }
    // Officers draw their blade for the charge (ADR 0017 §3).
    if !super::blade_out(u) {
        if let Some(blade) = super::carried_blade(u) {
            return Some(Action::DrawBlade(blade));
        }
    }
    let bayonet = super::unfixed_bayonet(u)?;
    let (entry_id, _) = u.inventory.held_weapon_entry()?;
    Some(Action::FixBayonet { entry_id, bayonet })
}
