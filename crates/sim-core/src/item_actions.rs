//! Per-tick soldier action selection via typed candidate proposals filtered by doctrine.
//!
//! Each item/weapon category proposes a typed `ActionProposal` with an explicit `ActionPriority`.
//! `select` picks the highest-priority eligible proposal (at most one action per soldier per tick)
//! without mutating unit or world state, using typed `ItemId` / `WeaponSpec` lookups.

use crate::{
    aim::{self, hold_fire::holding, AimContext, AimTarget, WithholdReason},
    consumables,
    definitions::{weapon_spec, BayonetSpec, WeaponSpec},
    formations::FirePermission,
    inventory::ItemId,
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Medical(ItemId),
    /// Opportunistic out-of-contact buddy field-dressing stabilization (ADR 0023 Q1).
    BuddyStabilize {
        item: ItemId,
        patient_idx: usize,
    },
    Water(ItemId),
    Ration(ItemId),
    Grenade {
        item: ItemId,
        target_idx: usize,
        moving_multiplier: f64,
    },
    Fire {
        entry_id: u32,
        target: AimTarget,
        moving_multiplier: f64,
        weapon: &'static WeaponSpec,
        degraded_self_defense: bool,
    },
    /// Close-combat strike at an adjacent enemy (ADR 0015 §4); `free` = disengagement strike.
    Strike {
        target_idx: usize,
        free: bool,
    },
    /// Timed magazine reload (ADR 0016 §3).
    Reload(crate::magazine::ReloadPlan),
    /// Timed blade draw or sheathe (ADR 0017 §2).
    DrawBlade(&'static crate::definitions::BladeSpec),
    SheatheBlade(&'static crate::definitions::BladeSpec),
    /// Timed bayonet fixing (ADR 0015 §2).
    FixBayonet {
        entry_id: u32,
        bayonet: &'static BayonetSpec,
    },
    /// Ordered beaten-zone shot withheld by a known friendly in zone or corridor; resolved in
    /// combat by `resolve_danger_close` (refusal or stressed fire anyway, ADR 0024 §4).
    DangerCloseFire {
        entry_id: u32,
        target: AimTarget,
        moving_multiplier: f64,
        weapon: &'static WeaponSpec,
    },
}

#[inline]
fn is_moving_behavior(behavior: &Behavior) -> bool {
    matches!(
        behavior,
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating
    )
}

#[inline]
fn can_attack(unit: &Unit, tick: u32) -> bool {
    // A drawn blade holsters the firearm (ADR 0017 §2); broken soldiers do not attack.
    if unit.is_broken() || crate::melee::blade_out(unit) {
        return false;
    }
    match unit.combat.behavior {
        Behavior::Engaging | Behavior::Defending => true,
        // Down between rushes under fire, doctrine `fireWhileRushing` (ADR 0025 §6).
        Behavior::Advancing | Behavior::Investigating
            if unit.doctrine.fire_while_rushing
                && unit.morale.as_ref().is_some_and(|m| {
                    crate::morale::approach::rush_down(m.approach, unit.placement.id, tick)
                }) =>
        {
            true
        }
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating => {
            unit.doctrine.fire_while_moving
        }
        // Pinned soldiers fire from where they lie; crawling to cover follows the moving rule.
        Behavior::Pinned => unit.nav.goal.is_none() || unit.doctrine.fire_while_moving,
        // Charging soldiers do not stop to fire; melee uses `propose_melee` instead.
        Behavior::Searching
        | Behavior::Dead
        | Behavior::Incapacitated
        | Behavior::Routing
        | Behavior::Surrendered
        | Behavior::Fled
        | Behavior::Charging
        | Behavior::Melee => false,
    }
}

#[inline]
fn can_fire_order(unit: &Unit, tick: u32) -> bool {
    if unit.is_broken() || crate::melee::blade_out(unit) {
        return false;
    }
    can_attack(unit, tick)
        || (unit.combat.behavior == Behavior::Searching
            && (unit.nav.goal.is_none() || unit.doctrine.fire_while_moving))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ActionPriority {
    ReloadTopUp = 1,
    Fire = 2,
    Reload = 3,
    BuddyStabilize = 4,
    Grenade = 5,
    Ration = 6,
    Water = 7,
    Medical = 8,
}

#[derive(Clone, Copy)]
struct ActionProposal {
    priority: ActionPriority,
    action: Action,
}

struct ActionContext<'a> {
    unit_idx: usize,
    unit: &'a Unit,
    units: &'a [Unit],
    spatial: &'a SpatialGrid,
    terrain: Terrain<'a>,
    tick: u32,
    observed: &'a [Sighting],
    fire_permission: FirePermission,
    active_mount_gunner: bool,
    has_bleeding_wia: bool,
    claimed_patients: &'a [usize],
}

fn propose_medical(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let item = crate::wounds::select_self_medical(ctx.unit, ctx.tick, ctx.observed.is_empty())?;
    Some(ActionProposal {
        priority: ActionPriority::Medical,
        action: Action::Medical(item),
    })
}

fn propose_buddy_stabilize(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if !ctx.has_bleeding_wia {
        return None;
    }
    let (item, patient_idx) = crate::wounds::select_buddy_stabilize(
        ctx.unit_idx,
        ctx.unit,
        ctx.units,
        ctx.claimed_patients,
        ctx.observed.is_empty(),
    )?;
    Some(ActionProposal {
        priority: ActionPriority::BuddyStabilize,
        action: Action::BuddyStabilize { item, patient_idx },
    })
}

fn propose_need(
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

fn propose_water(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    propose_need(
        ctx,
        ctx.unit.sustainment.hydration,
        ItemCategory::Water,
        ActionPriority::Water,
        Action::Water,
    )
}

fn propose_ration(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    propose_need(
        ctx,
        ctx.unit.sustainment.nutrition,
        ItemCategory::Ration,
        ActionPriority::Ration,
        Action::Ration,
    )
}

fn propose_grenade(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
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

fn propose_fire(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if ctx.active_mount_gunner
        || ctx.fire_permission == FirePermission::HoldVolley
        || holding(ctx.unit, ctx.units, ctx.observed, ctx.tick)
    {
        return None;
    }
    let u = ctx.unit;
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
    let (target, withheld) =
        aim::select_fire_with_compliance(&aim_ctx, weapon, moving_multiplier, can_direct, degraded);
    let Some(target) = target else {
        let Some((WithholdReason::FriendlyInZone | WithholdReason::FriendlyInCorridor, target)) =
            withheld
        else {
            return None;
        };
        return Some(ActionProposal {
            priority: ActionPriority::Fire,
            action: Action::DangerCloseFire {
                entry_id,
                target,
                moving_multiplier,
                weapon,
            },
        });
    };
    Some(ActionProposal {
        priority: ActionPriority::Fire,
        action: Action::Fire {
            entry_id,
            target,
            moving_multiplier,
            weapon,
            degraded_self_defense: degraded,
        },
    })
}

/// Refill an empty magazine (ADR 0016 §3). Blocked while broken or while a blade is drawn
/// (firearm is holstered, ADR 0017 §2).
fn propose_reload(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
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

/// Top up a partly filled magazine one round at a time while no enemy is in sight (ADR 0016 §3):
/// per-round magazines, and clip-loaded ones that take single cartridges (Gewehr 98).
fn propose_reload_top_up(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if ctx.active_mount_gunner
        || !ctx.unit.combat.attack_ready()
        || !ctx.observed.is_empty()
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

type Proposer = fn(&ActionContext<'_>) -> Option<ActionProposal>;

// Ordered from highest to lowest priority.
const PROPOSERS: [Proposer; 8] = [
    propose_medical,
    propose_water,
    propose_ration,
    propose_grenade,
    propose_buddy_stabilize,
    propose_reload,
    propose_fire,
    propose_reload_top_up,
];

fn select_for_unit(ctx: &ActionContext<'_>) -> Option<Action> {
    if !ctx.unit.can_act() {
        return None;
    }
    if let Some(target_idx) = ctx.unit.melee.free_strike {
        if crate::melee::melee_spec(ctx.unit, ctx.tick).is_some() {
            return Some(Action::Strike {
                target_idx,
                free: true,
            });
        }
    }
    if ctx.unit.melee.contact {
        return crate::melee::actions::contact_action(ctx.unit, ctx.units, ctx.terrain, ctx.tick);
    }
    if ctx.unit.combat.behavior == Behavior::Charging {
        return crate::melee::actions::charge_action(ctx.unit);
    }
    if crate::melee::blade_out(ctx.unit) && ctx.unit.combat.attack_ready() {
        let nearest = ctx
            .observed
            .first()
            .map(|s| ctx.unit.nav.position.distance(s.position));
        if crate::melee::should_sheathe(ctx.unit, ctx.tick, nearest) {
            if let Some(blade) = crate::melee::drawn_blade(ctx.unit, ctx.tick) {
                return Some(Action::SheatheBlade(blade));
            }
        }
    }
    // Proposers are ordered from highest to lowest priority; select the highest-priority proposal.
    let mut best: Option<ActionProposal> = None;
    for propose in PROPOSERS {
        if let Some(proposal) = propose(ctx) {
            if best.is_none_or(|current| proposal.priority > current.priority) {
                best = Some(proposal);
                break;
            }
        }
    }
    best.map(|p| p.action)
}

pub(crate) fn select(
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    tick: u32,
    observations: &[Vec<Sighting>],
    fire_permissions: &[FirePermission],
    mounts: Option<&crate::mounts::MountSystem>,
) -> Vec<Option<Action>> {
    let has_bleeding_wia = units
        .iter()
        .any(|u| u.is_incapacitated() && u.is_bleeding());
    let mut claimed_patients = Vec::new();
    let mut out = Vec::with_capacity(units.len());
    for (i, unit) in units.iter().enumerate() {
        let ctx = ActionContext {
            unit_idx: i,
            unit,
            units,
            spatial,
            terrain,
            tick,
            observed: &observations[i],
            fire_permission: fire_permissions.get(i).copied().unwrap_or_default(),
            active_mount_gunner: mounts.is_some_and(|ms| ms.is_active_gunner(i, units)),
            has_bleeding_wia,
            claimed_patients: &claimed_patients,
        };
        let picked = select_for_unit(&ctx);
        if let Some(Action::BuddyStabilize { patient_idx, .. }) = picked {
            claimed_patients.push(patient_idx);
        }
        out.push(picked);
    }
    out
}
