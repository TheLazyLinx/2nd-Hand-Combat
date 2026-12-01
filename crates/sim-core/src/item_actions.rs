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
    perception::Sighting,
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
    // A drawn blade holsters the firearm (ADR 0017 §2); broken soldiers do not attack.
    if unit.is_broken() || crate::melee::blade_out(unit) {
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
    ReloadTopUp = 1,
    Fire = 2,
    Reload = 3,
    Grenade = 4,
    Ration = 5,
    Water = 6,
    Medical = 7,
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
    observed: &'a [Sighting],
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
    for &s in ctx.observed {
        if !s.fresh {
            continue;
        }
        let j = s.index;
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
            .filter(|k| {
                k.fresh
                    && ctx.units[k.index].nav.position.distance(target) <= consumables::BLAST_RADIUS
                    && ballistics::blast_reaches(
                        ctx.terrain,
                        target,
                        ctx.units[k.index].nav.position,
                        ctx.units[k.index].def,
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
    // Magazine-less weapons check carried ammunition exactly as before (legacy-identical).
    if !crate::magazine::can_fire(u, entry_id, weapon) {
        return None;
    }
    let moving_multiplier = if is_moving_behavior(&u.combat.behavior) {
        weapon.moving_fire_multiplier * u.def.moving_fire_multiplier
    } else {
        1.0
    };
    // `maxShootersPerTarget`: skip targets already engaged by enough friends; if every valid
    // target is, fire at the first anyway. `0` keeps the pre-existing first-valid choice.
    let limit = u.doctrine.max_shooters_per_target;
    let mut saturated: Option<ActionProposal> = None;
    for &s in ctx.observed {
        let j = s.index;
        let target = &ctx.units[j];
        if u.nav.position.distance(s.position) > weapon.range {
            // `ctx.observed` is sorted by ascending observed distance (then unit ID).
            break;
        }
        let revealed = ctx.tick < target.combat.revealed_until;
        if !s.fresh {
            let spot = u.def.spotting_range * target.def.conspicuity;
            let live_dist = u.nav.position.distance(target.nav.position);
            if live_dist > weapon.range
                || live_dist > spot + 1e-6
                || !map::detectable_t(
                    ctx.terrain,
                    u.nav.position,
                    target.nav.position,
                    u.def,
                    target.def,
                    revealed,
                )
            {
                continue;
            }
        }
        if let Some(aim_height) = map::shot_aim_height_t(
            ctx.terrain,
            u.nav.position,
            target.nav.position,
            u.def,
            target.def,
            revealed,
        ) {
            let proposal = ActionProposal {
                priority: ActionPriority::Fire,
                action: Action::Fire {
                    entry_id,
                    target_idx: j,
                    aim_height,
                    moving_multiplier,
                    weapon,
                },
            };
            if limit == 0 || shooters_on(ctx, j) < limit {
                return Some(proposal);
            }
            saturated.get_or_insert(proposal);
        }
    }
    saturated
}

/// Friends within voice range who fired at unit `j` within `fire_target_memory_seconds`, read
/// from friendly state before this tick's fire (simultaneous resolution is kept).
fn shooters_on(ctx: &ActionContext<'_>, j: usize) -> u32 {
    let u = ctx.unit;
    let target_id = ctx.units[j].placement.id;
    let window = (crate::definitions::TUNING.fire_target_memory_seconds / STEP).round() as u32;
    let (pos, faction, radius) = (u.nav.position, u.placement.faction, u.def.voice_range);
    let mut n = 0;
    ctx.spatial
        .query_ally_radius(pos, radius, faction, |entry| {
            let friend = &ctx.units[entry.index()];
            if entry.faction == faction
                && friend.placement.id != u.placement.id
                && entry.position.distance(pos) <= radius
                && friend.can_act()
                && friend
                    .combat
                    .fire_target
                    .is_some_and(|(id, t)| id == target_id && ctx.tick.saturating_sub(t) <= window)
            {
                n += 1;
            }
        });
    n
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
    let mut round_ready = false;
    if let Some((entry_id, weapon_id)) = u.inventory.held_weapon_entry() {
        let weapon = weapon_spec(weapon_id);
        round_ready = !crate::melee::blade_out(u) && crate::magazine::can_fire(u, entry_id, weapon);
        if round_ready && u.combat.weapon_ready(entry_id) {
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
    // No round loaded: draw a carried blade if doctrine allows (ADR 0017 §3).
    if !round_ready && !crate::melee::blade_out(u) && crate::melee::wants_cold_steel(u) {
        if let Some(blade) = crate::melee::carried_blade(u) {
            return u.combat.attack_ready().then_some(Action::DrawBlade(blade));
        }
    }
    let can_strike = crate::melee::melee_spec(u, ctx.tick).is_some();
    (can_strike && u.melee.strike_cooldown == 0 && u.combat.attack_ready()).then_some(
        Action::Strike {
            target_idx: j,
            free: false,
        },
    )
}

/// Charging soldiers only fix a bayonet (doctrine `onCharge`); they neither fire nor use items.
fn propose_fix_bayonet(ctx: &ActionContext<'_>) -> Option<Action> {
    let u = ctx.unit;
    if u.doctrine.bayonet != BayonetPolicy::OnCharge || !u.combat.attack_ready() {
        return None;
    }
    // Officers draw their blade for the charge (ADR 0017 §3).
    if !crate::melee::blade_out(u) {
        if let Some(blade) = crate::melee::carried_blade(u) {
            return Some(Action::DrawBlade(blade));
        }
    }
    let bayonet = crate::melee::unfixed_bayonet(u)?;
    let (entry_id, _) = u.inventory.held_weapon_entry()?;
    Some(Action::FixBayonet { entry_id, bayonet })
}

/// Refill an empty magazine (ADR 0016 §3). Blocked while broken or while a blade is drawn
/// (firearm is holstered, ADR 0017 §2).
fn propose_reload(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if !ctx.unit.combat.attack_ready() || ctx.unit.is_broken() || crate::melee::blade_out(ctx.unit)
    {
        return None;
    }
    let plan = crate::magazine::plan(ctx.unit, false)?;
    Some(ActionProposal {
        priority: ActionPriority::Reload,
        action: Action::Reload(plan),
    })
}

/// Top up a partly filled per-round magazine while no enemy is in sight (ADR 0016 §3).
fn propose_reload_top_up(ctx: &ActionContext<'_>) -> Option<ActionProposal> {
    if !ctx.unit.combat.attack_ready()
        || !ctx.observed.is_empty()
        || ctx.unit.is_broken()
        || crate::melee::blade_out(ctx.unit)
    {
        return None;
    }
    let plan = crate::magazine::plan(ctx.unit, true)?;
    let per_round = ctx
        .unit
        .inventory
        .held_weapon_spec()
        .and_then(|w| w.magazine)
        .is_some_and(|m| matches!(m.reload, crate::definitions::Reload::PerRound { .. }));
    per_round.then_some(ActionProposal {
        priority: ActionPriority::ReloadTopUp,
        action: Action::Reload(plan),
    })
}

type Proposer = fn(&ActionContext<'_>) -> Option<ActionProposal>;

// Ordered from highest to lowest priority.
const PROPOSERS: [Proposer; 7] = [
    propose_medical,
    propose_water,
    propose_ration,
    propose_grenade,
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
        return propose_melee(ctx);
    }
    if ctx.unit.combat.behavior == Behavior::Charging {
        return propose_fix_bayonet(ctx);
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
