//! Per-category action proposers (medical, buddy aid, water, ration, grenade, fire, reload).
//! Each reads only the `ActionContext` and returns at most one typed proposal. An aim-skilled
//! soldier's fire proposal lines up and aims before it fires (ADR 0026, `aim::timing`).

use super::*;
use crate::{
    aim::timing::{plan_shot, Release, ShotPlan},
    definitions::{REVEAL_TICKS, STEP},
};

pub(super) fn propose_medical(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    // A man running away does not stop to bandage himself (breaking ends a dressing, ADR 0031 §2).
    // Nor does he start with his hands on the bolt or a half-done reload.
    if !ctx.unit.can_dress_himself() || !ctx.unit.combat.attack_ready() {
        return None;
    }
    let item = crate::wounds::select_self_medical(ctx.unit, ctx.tick, ctx.observed.is_empty())?;
    Some(ActionProposal {
        priority: ActionPriority::Medical,
        action: Action::Medical(item),
    })
}

pub(super) fn propose_buddy_stabilize(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if !ctx.has_bleeding_wia {
        return None;
    }
    let (item, patient_idx) = crate::wounds::aid::select_buddy_stabilize(
        ctx.unit_idx,
        ctx.unit,
        ctx.units,
        ctx.claimed_patients,
        ctx.observed.is_empty() && in_lull(ctx.unit, ctx.tick),
    )?;
    Some(ActionProposal {
        priority: ActionPriority::BuddyStabilize,
        action: Action::BuddyStabilize { item, patient_idx },
    })
}

pub(super) fn propose_need(
    ctx: &ActionContext<'_>,
    value: f64,
    cat: ItemCategory,
    priority: ActionPriority,
    wrap: fn(ItemId) -> Action,
) -> Option<ActionProposal> {
    (value <= consumables::NEED_USE_THRESHOLD)
        .then(|| ctx.unit.inventory.find_usable_category(cat))
        .flatten()
        .map(|item| ActionProposal {
            priority,
            action: wrap(item),
        })
}

pub(super) fn propose_water(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    propose_need(
        ctx,
        ctx.unit.sustainment.hydration,
        ItemCategory::Water,
        ActionPriority::Water,
        Action::Water,
    )
}

pub(super) fn propose_ration(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    propose_need(
        ctx,
        ctx.unit.sustainment.nutrition,
        ItemCategory::Ration,
        ActionPriority::Ration,
        Action::Ration,
    )
}

pub(super) fn propose_grenade(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    if !can_attack(u, ctx.tick)
        || !u.combat.attack_ready()
        || holding(u, ctx.units, ctx.observed, ctx.tick)
    {
        return None;
    }
    let (item, target_idx) =
        consumables::select_grenade_target(u, ctx.units, ctx.spatial, ctx.terrain, ctx.observed)?;
    let moving_multiplier = if is_moving_behavior(&u.combat.behavior) {
        u.def.moving_fire_multiplier
    } else {
        1.0
    };
    Some(ActionProposal {
        priority: ActionPriority::Grenade,
        action: Action::Grenade {
            item,
            target_idx,
            moving_multiplier,
        },
    })
}

pub(super) fn propose_fire(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    // A soldier holding for a volley still lines up and aims if he has the skill (ADR 0026 §6).
    if ctx.active_mount_gunner
        || (ctx.fire_permission == FirePermission::HoldVolley && u.def.aim.is_none())
        || holding(u, ctx.units, ctx.observed, ctx.tick)
    {
        return None;
    }
    let can_direct = can_attack(u, ctx.tick);
    if !can_direct && (u.combat.beaten_zone_order.is_none() || !can_fire_order(u, ctx.tick)) {
        return None;
    }
    let (entry_id, weapon_id) = u.inventory.held_weapon_entry()?;
    if !u.combat.weapon_ready(entry_id) {
        return None;
    }
    let weapon = weapon_spec(weapon_id);
    // Magazine-less weapons check carried ammunition exactly as before (legacy-identical).
    if !crate::magazine::can_fire(u, entry_id, weapon) {
        return None;
    }
    let moving_multiplier = if is_moving_behavior(&u.combat.behavior) {
        weapon.moving_fire_multiplier * u.def.moving_fire_multiplier
    } else {
        1.0
    };
    let aim_ctx = AimContext {
        unit_idx: ctx.unit_idx,
        unit: u,
        units: ctx.units,
        spatial: ctx.spatial,
        terrain: ctx.terrain,
        tick: ctx.tick,
        observed: ctx.observed,
    };
    let degraded = ctx.fire_permission == FirePermission::DegradedSelfDefense;
    let choice =
        aim::select_fire_with_compliance(&aim_ctx, weapon, moving_multiplier, can_direct, degraded);
    let (target, danger_close) = match (choice.target, choice.withheld) {
        (Some(target), _) => (target, false),
        (
            None,
            Some((WithholdReason::FriendlyInZone | WithholdReason::FriendlyInCorridor, target)),
        ) => (target, true),
        // Holding his aim on a man who has just gone out of sight (ADR 0026 §1).
        // Or stepping past a friend in his way (ADR 0019 §4), if he is not on the move already.
        _ => {
            return match choice.side_step.filter(|_| !u.en_route()) {
                Some(to) => Some(ActionProposal {
                    priority: ActionPriority::Fire,
                    action: Action::StepAside {
                        // A step begun is finished before he judges the next.
                        to: u.nav.side_step.unwrap_or(to),
                        holding: choice.holding,
                    },
                }),
                None => choice.holding.then(|| aiming(None)),
            };
        }
    };
    let aim_seconds = match u.def.aim {
        None => None,
        Some(skill) => {
            let release = match ctx.fire_permission {
                FirePermission::HoldVolley => Release::Hold,
                FirePermission::FireOnCommand => Release::OnCommand,
                FirePermission::Allow | FirePermission::DegradedSelfDefense => Release::Aimed,
            };
            let moving = is_moving_behavior(&u.combat.behavior);
            match plan_shot(&aim_ctx, skill, weapon, target, moving, release) {
                ShotPlan::Start(start) => return Some(aiming(Some(start))),
                ShotPlan::Wait => return Some(aiming(None)),
                ShotPlan::Fire { aim_seconds } => Some(aim_seconds),
            }
        }
    };
    let action = if danger_close {
        Action::DangerCloseFire {
            entry_id,
            target,
            moving_multiplier,
            weapon,
            aim_seconds,
        }
    } else {
        Action::Fire {
            entry_id,
            target,
            moving_multiplier,
            weapon,
            degraded_self_defense: degraded,
            aim_seconds,
        }
    };
    Some(ActionProposal {
        priority: ActionPriority::Fire,
        action,
    })
}

/// Lining up or aiming holds the fire slot, so nothing lower-priority takes the rifle off target.
fn aiming(start: Option<aim::timing::AimStart>) -> ActionProposal {
    ActionProposal {
        priority: ActionPriority::Fire,
        action: Action::Aim(start),
    }
}

/// Refill an empty magazine (ADR 0016 §3). Blocked while broken or while a blade is drawn
/// (firearm is holstered, ADR 0017 §2).
pub(super) fn propose_reload(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if ctx.active_mount_gunner
        || !ctx.unit.combat.attack_ready()
        || ctx.unit.is_broken()
        || crate::melee::blade_out(ctx.unit)
    {
        return None;
    }
    let plan = crate::magazine::plan(ctx.unit, false)?;
    Some(ActionProposal {
        priority: ActionPriority::Reload,
        action: Action::Reload(plan),
    })
}

/// How long the fighting must have paused before a soldier tops up a partly filled magazine
/// (ADR 0016 §3) or sees to a wounded comrade (ADR 0023), provisional.
const LULL_SECONDS: f64 = 10.0;

/// A pause in the fighting as far as `u` can tell: no fire coming at him, and within `LULL_SECONDS`
/// he has not fired, nor seen, been hit by, or heard reported an enemy. An enemy who has only just ducked out of sight
/// is no lull.
fn in_lull(u: &Unit, tick: u32) -> bool {
    let recent = |at: u32| f64::from(tick.saturating_sub(at)) * STEP < LULL_SECONDS;
    // Both are 0 until his first contact and his first shot.
    let happened = |at: u32| at > 0 && recent(at);
    !happened(u.perception.last_contact)
        && !happened(u.combat.revealed_until.saturating_sub(REVEAL_TICKS))
        && !u.perception.threats_slice().iter().any(|t| recent(t.tick))
        && u.morale.as_ref().is_none_or(|m| m.suppression <= 0.0)
}

/// Top up a partly filled magazine one round at a time in a lull (ADR 0016 §3): per-round
/// magazines, and clip-loaded ones that take single cartridges (Gewehr 98).
pub(super) fn propose_reload_top_up(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if ctx.active_mount_gunner
        || !ctx.unit.combat.attack_ready()
        || !ctx.observed.is_empty()
        || !in_lull(ctx.unit, ctx.tick)
        || ctx.unit.is_broken()
        || crate::melee::blade_out(ctx.unit)
    {
        return None;
    }
    let plan = crate::magazine::plan(ctx.unit, true)?;
    let single_rounds = ctx
        .unit
        .inventory
        .held_weapon_spec()
        .and_then(|w| w.magazine)
        .is_some_and(|m| {
            matches!(
                m.reload,
                crate::definitions::Reload::PerRound { .. }
                    | crate::definitions::Reload::Clip {
                        single_round_seconds: Some(_),
                        ..
                    }
            )
        });
    single_rounds.then_some(ActionProposal {
        priority: ActionPriority::ReloadTopUp,
        action: Action::Reload(plan),
    })
}
