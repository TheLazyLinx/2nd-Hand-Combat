//! Per-tick soldier action selection via typed candidate proposals filtered by doctrine.
//!
//! Each item/weapon category proposes a typed `ActionProposal` with an explicit `ActionPriority`.
//! `select` picks the highest-priority eligible proposal (at most one action per soldier per tick)
//! without mutating unit or world state, using typed `ItemId` / `WeaponSpec` lookups.

use crate::{
    ballistics, consumables,
    definitions::{weapon_spec, BayonetSpec, WeaponSpec, STEP},
    inventory::ItemId,
    map,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Medical(ItemId),
    Water(ItemId),
    Ration(ItemId),
    Grenade {
        item: ItemId,
        target_idx: usize,
        moving_multiplier: f64,
    },
    Fire {
        entry_id: u32,
        target_idx: usize,
        aim_height: f64,
        moving_multiplier: f64,
        weapon: &'static WeaponSpec,
    },
    /// Close-combat strike at an adjacent enemy (ADR 0015 §4); `free` = disengagement strike.
    Strike {
        target_idx: usize,
        free: bool,
    },
    /// Timed bayonet fixing (ADR 0015 §2).
    FixBayonet {
        entry_id: u32,
        bayonet: &'static BayonetSpec,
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
fn can_attack(unit: &Unit) -> bool {
    if unit.is_broken() {
        return false;
    }
    match unit.combat.behavior {
        Behavior::Engaging | Behavior::Defending => true,
        Behavior::Advancing | Behavior::FallingBack | Behavior::Investigating => {
            unit.doctrine.fire_while_moving
        }
        // Pinned soldiers fire from where they lie; crawling to cover follows the moving rule.
        Behavior::Pinned => unit.nav.goal.is_none() || unit.doctrine.fire_while_moving,
        // Charging soldiers do not stop to fire; melee uses `propose_melee` instead.
        Behavior::Searching
        | Behavior::Dead
        | Behavior::Routing
        | Behavior::Surrendered
        | Behavior::Fled
        | Behavior::Charging
        | Behavior::Melee => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ActionPriority {
    Fire = 1,
    Grenade = 2,
    Ration = 3,
    Water = 4,
    Medical = 5,
}

#[derive(Clone, Copy)]
struct ActionProposal {
    priority: ActionPriority,
    action: Action,
}

struct ActionContext<'a> {
    unit: &'a Unit,
    units: &'a [Unit],
    spatial: &'a SpatialGrid,
    terrain: Terrain<'a>,
    tick: u32,
    observed: &'a [usize],
}

fn propose_medical(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    let med = &u.doctrine.medical;
    let hp_cutoff = u.vitals.max_hp * med.hp_threshold / 100.0;
    if u.vitals.hp > hp_cutoff || u.vitals.hp >= u.vitals.max_hp {
        return None;
    }
    let item = u.inventory.find_usable_category(ItemCategory::Medical)?;
    let medical_due = u
        .combat
        .last_medical
        .is_none_or(|last| ctx.tick.saturating_sub(last) as f64 * STEP >= med.cooldown_seconds);
    if !medical_due {
        return None;
    }
    let allowed = match med.policy {
        MedicalPolicy::Never => false,
        MedicalPolicy::OutOfContact => {
            ctx.observed.is_empty()
                && ctx.tick.saturating_sub(u.perception.last_contact) as f64 * STEP
                    >= med.safe_seconds
        }
        MedicalPolicy::LowHealth => true,
    };
    allowed.then_some(ActionProposal {
        priority: ActionPriority::Medical,
        action: Action::Medical(item),
    })
}

fn propose_water(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    if u.sustainment.hydration > consumables::NEED_USE_THRESHOLD {
        return None;
    }
    let item = u.inventory.find_usable_category(ItemCategory::Water)?;
    Some(ActionProposal {
        priority: ActionPriority::Water,
        action: Action::Water(item),
    })
}

fn propose_ration(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    if u.sustainment.nutrition > consumables::NEED_USE_THRESHOLD {
        return None;
    }
    let item = u.inventory.find_usable_category(ItemCategory::Ration)?;
    Some(ActionProposal {
        priority: ActionPriority::Ration,
        action: Action::Ration(item),
    })
}

fn propose_grenade(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    if !can_attack(u) || !u.combat.attack_ready() {
        return None;
    }
    let grenade = &u.doctrine.grenades;
    if grenade.policy == GrenadePolicy::Never
        || (grenade.policy == GrenadePolicy::EmptyRifleOnly && u.has_weapon_ammo())
    {
        return None;
    }
    let item = u.inventory.find_usable_category(ItemCategory::Grenade)?;
    let safe_radius = consumables::BLAST_RADIUS + grenade.safety_margin;
    for &j in ctx.observed {
        let target = ctx.units[j].nav.position;
        if u.nav.position.distance(target) > grenade.max_distance
            || !map::clear_t(ctx.terrain, u.nav.position, target, u.def, ctx.units[j].def)
            || ctx
                .spatial
                .any_ally_in_radius(target, safe_radius, u.placement.faction, |ally| {
                    !is_hostile(ally.faction, u.placement.faction)
                        && ally.position.distance(target) <= safe_radius
                })
        {
            continue;
        }
        let affected = ctx
            .observed
            .iter()
            .filter(|&&k| {
                ctx.units[k].nav.position.distance(target) <= consumables::BLAST_RADIUS
                    && ballistics::blast_reaches(
                        ctx.terrain,
                        target,
                        ctx.units[k].nav.position,
                        ctx.units[k].def,
                    )
            })
            .count();
        if grenade.policy != GrenadePolicy::Clusters || affected >= grenade.min_enemies as usize {
            let moving_multiplier = if is_moving_behavior(&u.combat.behavior) {
                u.def.moving_fire_multiplier
            } else {
                1.0
            };
            return Some(ActionProposal {
                priority: ActionPriority::Grenade,
                action: Action::Grenade {
                    item,
                    target_idx: j,
                    moving_multiplier,
                },
            });
        }
    }
    None
}

fn propose_fire(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    let u = ctx.unit;
    if !can_attack(u) {
        return None;
    }
    let (entry_id, weapon_id) = u.inventory.held_weapon_entry()?;
    if !u.combat.weapon_ready(entry_id) {
        return None;
    }
    let weapon = weapon_spec(weapon_id);
    if !u.inventory.can_use_item(weapon.ammo_item) {
        return None;
    }
    let moving_multiplier = if is_moving_behavior(&u.combat.behavior) {
        weapon.moving_fire_multiplier * u.def.moving_fire_multiplier
    } else {
        1.0
    };
    for &j in ctx.observed {
        let target = &ctx.units[j];
        if u.nav.position.distance(target.nav.position) > weapon.range {
            // `ctx.observed` is sorted by ascending distance (then unit ID), so no further target is in range.
            break;
        }
        if let Some(aim_height) = map::shot_aim_height_t(
            ctx.terrain,
            u.nav.position,
            target.nav.position,
            u.def,
            target.def,
            ctx.tick < target.combat.revealed_until,
        ) {
            return Some(ActionProposal {
                priority: ActionPriority::Fire,
                action: Action::Fire {
                    entry_id,
                    target_idx: j,
                    aim_height,
                    moving_multiplier,
                    weapon,
                },
            });
        }
    }
    None
}

/// In melee contact: point-blank fire at the opponent through normal ballistics when a round is
/// ready, otherwise a strike when the strike cooldown allows (ADR 0015 §4). No other actions.
fn propose_melee(ctx: &ActionContext<'_>) -> Option<Action> {
    let u = ctx.unit;
    let opponent_id = u.melee.opponent?;
    let j = ctx
        .units
        .binary_search_by_key(&opponent_id, |x| x.placement.id)
        .ok()?;
    let target = &ctx.units[j];
    if let Some((entry_id, weapon_id)) = u.inventory.held_weapon_entry() {
        let weapon = weapon_spec(weapon_id);
        if u.combat.weapon_ready(entry_id) && u.inventory.can_use_item(weapon.ammo_item) {
            if let Some(aim_height) = map::shot_aim_height_t(
                ctx.terrain,
                u.nav.position,
                target.nav.position,
                u.def,
                target.def,
                ctx.tick < target.combat.revealed_until,
            ) {
                return Some(Action::Fire {
                    entry_id,
                    target_idx: j,
                    aim_height,
                    moving_multiplier: 1.0,
                    weapon,
                });
            }
        }
    }
    (u.melee.strike_cooldown == 0 && u.combat.attack_ready()).then_some(Action::Strike {
        target_idx: j,
        free: false,
    })
}

/// Charging soldiers only fix a bayonet (doctrine `onCharge`); they neither fire nor use items.
fn propose_fix_bayonet(ctx: &ActionContext<'_>) -> Option<Action> {
    let u = ctx.unit;
    if u.doctrine.bayonet != BayonetPolicy::OnCharge || !u.combat.attack_ready() {
        return None;
    }
    let bayonet = crate::melee::unfixed_bayonet(u)?;
    let (entry_id, _) = u.inventory.held_weapon_entry()?;
    Some(Action::FixBayonet { entry_id, bayonet })
}

type Proposer = fn(&ActionContext<'_>) -> Option<ActionProposal>;

const PROPOSERS: [Proposer; 5] = [
    propose_medical,
    propose_water,
    propose_ration,
    propose_grenade,
    propose_fire,
];

fn select_for_unit(ctx: &ActionContext<'_>) -> Option<Action> {
    if !ctx.unit.can_act() {
        return None;
    }
    if let Some(target_idx) = ctx.unit.melee.free_strike {
        return Some(Action::Strike {
            target_idx,
            free: true,
        });
    }
    if ctx.unit.melee.contact {
        return propose_melee(ctx);
    }
    if ctx.unit.combat.behavior == Behavior::Charging {
        return propose_fix_bayonet(ctx);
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
    observations: &[Vec<usize>],
) -> Vec<Option<Action>> {
    units
        .iter()
        .enumerate()
        .map(|(i, unit)| {
            let ctx = ActionContext {
                unit,
                units,
                spatial,
                terrain,
                tick,
                observed: &observations[i],
            };
            select_for_unit(&ctx)
        })
        .collect()
}
