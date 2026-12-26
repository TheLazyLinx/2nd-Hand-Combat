//! Post-movement perception refresh, per-tick item/weapon action execution, traced shots,
//! dispersed grenade blasts, impact event recording, and simultaneous damage.

use crate::{
    aim::{self, FireContext, FireRequest},
    battle::StepTimer,
    consumables,
    item_actions::Action,
    morale::events::SuppressionPads,
    orders::compliance::resolve_danger_close,
    perception,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
    world::WorldView,
};

/// Everything the combat stage reads and writes this tick.
pub(crate) struct CombatStage<'a> {
    pub units: &'a mut [Unit],
    pub spatial: &'a mut SpatialGrid,
    pub terrain: Terrain<'a>,
    pub rng: &'a mut u64,
    pub tick: u32,
    /// Pre-movement sightings, refreshed into `observations` for units that moved or were seen.
    pub pre_observations: &'a [Vec<perception::Sighting>],
    pub moved: &'a [bool],
    pub observations: &'a mut [Vec<perception::Sighting>],
    pub sight_marks: &'a mut perception::SightMarks,
    pub impacts: &'a mut Vec<ImpactEvent>,
    /// Opt-in bench shot log (`shot_log`); `None` in play.
    pub shot_log: Option<&'a mut Vec<crate::shot_log::ShotRecord>>,
    pub pads: SuppressionPads,
    /// Close-combat contact query radius; `0.0` skips melee contact (ADR 0015).
    pub melee_radius: f64,
    /// Present only when the system is enabled for this battle.
    pub morale: Option<&'a mut crate::morale::MoraleSystem>,
    pub formations: Option<&'a mut crate::formations::FormationSystem>,
    pub mounts: Option<&'a mut crate::mounts::MountSystem>,
    pub compliance_out: &'a mut Vec<(usize, ComplianceEventKind)>,
    pub scratch: &'a mut CombatScratch,
}

/// Combat-stage buffers kept across ticks so the stage does not allocate; each is cleared (and
/// `heals` sized) at the start of every stage, so it starts as a fresh buffer would.
#[derive(Default)]
pub(crate) struct CombatScratch {
    pub(crate) shells: Vec<crate::artillery::Strike>,
    near_misses: Vec<crate::ballistics::NearMiss>,
    suppression: Vec<(usize, f64)>,
    hits: Vec<crate::wounds::IncomingHit>,
    buddy_aids: Vec<(usize, usize)>,
    heals: Vec<f64>,
    /// Per unit: took no action this tick (free to dig, ADR 0031 §5).
    idle: Vec<bool>,
}

impl CombatScratch {
    /// Per unit, from the last combat stage: took no action.
    pub(crate) fn idle(&self) -> &[bool] {
        &self.idle
    }
}

pub(crate) fn execute_with_context<T: StepTimer>(stage: CombatStage<'_>, timer: &mut T) {
    let CombatStage {
        units,
        spatial,
        terrain,
        rng,
        tick,
        pre_observations,
        moved,
        observations,
        sight_marks,
        impacts,
        shot_log,
        pads,
        melee_radius,
        morale,
        formations,
        mounts,
        compliance_out,
        scratch,
    } = stage;
    let CombatScratch {
        shells,
        near_misses,
        suppression,
        hits,
        buddy_aids,
        heals,
        idle,
    } = scratch;
    near_misses.clear();
    suppression.clear();
    hits.clear();
    buddy_aids.clear();
    heals.clear();
    heals.resize(units.len(), 0.0);
    idle.clear();
    idle.resize(units.len(), false);
    if moved.iter().any(|&m| m) {
        spatial.rebuild(units);
    }
    perception::refresh_post_movement(
        WorldView {
            units,
            spatial,
            terrain,
            tick,
        },
        pre_observations,
        moved,
        sight_marks,
        observations,
    );
    for (i, (u, seen)) in units.iter_mut().zip(observations.iter()).enumerate() {
        u.perception.cue = sight_marks.cue(i);
        if let Some(freshest) = seen.iter().map(|s| s.observed_tick).max() {
            u.perception.last_contact = u.perception.last_contact.max(freshest);
        }
    }
    timer.mark_post_perception();
    for u in units.iter_mut() {
        // A prisoner's hands come free too, for his own wound.
        if u.is_present() {
            u.combat.tick_cooldowns();
            if u.melee.strike_cooldown > 0 {
                u.melee.strike_cooldown -= 1;
            }
        }
    }
    // Close-combat contact on post-movement positions; skipped when no unit can strike.
    // Newly contacted Broken units surrender immediately before pairing or combat actions.
    if melee_radius > 0.0 {
        if let Some(morale_sys) = morale {
            if morale_sys.enabled() {
                let surrendering =
                    crate::melee::broken_in_contact(units, spatial, terrain, melee_radius, tick);
                if !surrendering.is_empty() {
                    morale_sys.surrender_indices(units, &surrendering);
                    for obs in observations.iter_mut() {
                        obs.retain(|s| units[s.index].can_act());
                    }
                }
            }
        }
        crate::melee::update_contacts(units, spatial, terrain, melee_radius, tick, moved);
    }
    let fire_permissions = if let Some(f) = formations {
        f.step_pre_combat(
            WorldView {
                units,
                spatial,
                terrain,
                tick,
            },
            observations,
            rng,
            compliance_out,
        );
        f.fire_permissions()
    } else {
        &[]
    };
    // Dressings in progress finish or break off before anyone chooses this tick's action.
    crate::wounds::dressing::advance(units, tick, heals, buddy_aids);
    let actions = crate::item_actions::select(
        units,
        spatial,
        terrain,
        tick,
        observations,
        fire_permissions,
        mounts.as_deref(),
    );
    timer.mark_item_actions();
    let ctx = &mut FireContext {
        shells,
        units,
        spatial,
        terrain,
        rng,
        tick,
        pads,
        near_misses,
        suppression_scratch: suppression,
        hits,
        impacts,
        shot_log,
    };
    for (i, action) in actions.into_iter().enumerate() {
        let action = resolve_danger_close(action, i, &ctx.units[i], ctx.rng, compliance_out);
        idle[i] = action.is_none();
        let unit = &mut ctx.units[i];
        match action {
            Some(Action::Medical(item)) => {
                if crate::wounds::dressing::begin(unit, item, None, tick) {
                    unit.combat.last_medical = Some(tick);
                } else if unit.inventory.use_item_by_id(item).is_ok() {
                    unit.combat.last_medical = Some(tick);
                    heals[i] = consumables::heal_amount(item);
                }
            }
            Some(Action::BuddyStabilize { item, patient_idx }) => {
                // Timed: `dressing::advance` stabilizes him when it is done; instant for legacy
                // units without wounds.
                if !crate::wounds::dressing::begin(unit, item, Some(patient_idx), tick)
                    && crate::wounds::aid::spend(ctx.units, i, patient_idx, item)
                {
                    ctx.units[i]
                        .combat
                        .set_attack_cooldown((2.0 / crate::definitions::STEP) as u32);
                    buddy_aids.push((i, patient_idx));
                }
            }
            Some(Action::Water(item)) => {
                if unit.inventory.use_item_by_id(item).is_ok() {
                    unit.sustainment.hydration =
                        (unit.sustainment.hydration + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Ration(item)) => {
                if unit.inventory.use_item_by_id(item).is_ok() {
                    unit.sustainment.nutrition =
                        (unit.sustainment.nutrition + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Grenade {
                item,
                target_idx,
                moving_multiplier,
            }) => {
                consumables::execute_grenade(ctx, i, item, target_idx, moving_multiplier);
            }
            Some(Action::Fire {
                entry_id,
                target,
                moving_multiplier,
                weapon,
                degraded_self_defense,
                aim_seconds,
            }) => {
                aim::execute_fire(
                    FireRequest {
                        shooter_idx: i,
                        entry_id,
                        target,
                        moving_multiplier,
                        weapon,
                        degraded_self_defense,
                        aim_seconds,
                    },
                    ctx,
                );
            }
            Some(Action::Aim(start)) => match start {
                Some(start) => unit.combat.aim.begin(start),
                // Lining up, aiming or holding: his aim is still on its man.
                None => unit.combat.aim.keep(tick),
            },
            Some(Action::StepAside { to, holding }) => {
                unit.nav.side_step = Some(to);
                if holding {
                    unit.combat.aim.keep(tick);
                }
            }
            Some(Action::DrawBlade(blade)) => {
                crate::melee::start_drawing(unit, blade, tick);
            }
            Some(Action::SheatheBlade(blade)) => {
                crate::melee::start_sheathing(unit, blade, tick);
            }
            Some(Action::Reload(plan)) => {
                crate::magazine::apply(unit, plan, tick);
            }
            Some(Action::FixBayonet { entry_id, bayonet }) => {
                crate::melee::start_fixing(unit, entry_id, bayonet, tick);
            }
            Some(Action::Strike { target_idx, free }) => {
                crate::melee::resolve_strike(ctx, i, target_idx, free);
            }
            Some(Action::DangerCloseFire { .. }) | None => {}
        }
    }
    if let Some(mount_sys) = mounts {
        mount_sys.step_combat(ctx, observations, compliance_out);
    }
    crate::artillery::resolve(ctx);
    crate::wounds::resolve_combat_effects(ctx.units, ctx.hits, heals, buddy_aids, tick, ctx.rng);
    timer.mark_combat();
}

#[cfg(test)]
#[path = "combat_test_support.rs"]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::*;

#[cfg(test)]
#[path = "combat_tests.rs"]
mod tests;
