//! Per-tick soldier action selection via typed candidate proposals filtered by doctrine.
//!
//! Each item/weapon category proposes a typed `ActionProposal` with an explicit `ActionPriority`.
//! `select` picks the highest-priority eligible proposal (at most one action per soldier per tick)
//! without mutating unit or world state, using typed `ItemId` / `WeaponSpec` lookups. `mod.rs`
//! holds the action types, readiness gates, and selection; `proposals.rs` the per-category
//! proposers.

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

mod proposals;
use proposals::*;

#[cfg(test)]
mod tests;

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
        /// Seconds aimed (ADR 0026); `None` for an unaimed shot.
        aim_seconds: Option<f64>,
    },
    /// Lining up or aiming (ADR 0026 §1): `Some` starts a new line-up, `None` keeps aiming.
    Aim(Option<aim::timing::AimStart>),
    /// Stepping aside to `to` to see past a friend, keeping his aim if `holding` (ADR 0019 §4).
    StepAside {
        to: Point,
        holding: bool,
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
        aim_seconds: Option<f64>,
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
                    use crate::morale::approach::{beat_id, rush_down};
                    rush_down(m.approach, beat_id(unit), tick)
                }) =>
        {
            true
        }
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating => {
            unit.doctrine.fire_while_moving
        }
        // Pinned soldiers fire from where they lie; crawling to cover follows the moving rule.
        Behavior::Pinned => !unit.en_route() || unit.doctrine.fire_while_moving,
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
            && (!unit.en_route() || unit.doctrine.fire_while_moving))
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
    // Bandaging (ADR 0031 §2) occupies him until it is done or interrupted.
    if ctx.unit.combat.dressing.is_some() {
        return None;
    }
    if !ctx.unit.can_act() {
        // All a prisoner still does is see to his own wound.
        return propose_medical(ctx).map(|p| p.action);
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
    // A comrade already being dressed is claimed; nobody else starts on him.
    let mut claimed_patients: Vec<usize> = units
        .iter()
        .filter_map(|u| u.combat.dressing.and_then(|d| d.patient))
        .collect();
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
