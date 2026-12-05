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
};

#[cfg(test)]
use crate::terrain::TerrainCache;

#[cfg(test)]
pub(crate) fn execute(units: &mut [Unit], map: &ArenaMap, rng: &mut u64, tick: u32) {
    let mut impacts = Vec::new();
    execute_recording(units, map, rng, tick, &mut impacts);
}

#[cfg(test)]
pub(crate) fn execute_recording(
    units: &mut [Unit],
    map: &ArenaMap,
    rng: &mut u64,
    tick: u32,
    impacts: &mut Vec<ImpactEvent>,
) {
    let cache = TerrainCache::without_neighbors(map);
    let terrain = cache.view(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    let pre = vec![Vec::new(); units.len()];
    let moved = vec![true; units.len()];
    let mut post = vec![Vec::new(); units.len()];
    let pads = test_pads(units);
    let melee_radius = crate::melee::query_radius(units);
    execute_with_context(
        units,
        &mut spatial,
        terrain,
        rng,
        tick,
        &pre,
        &moved,
        &mut post,
        &mut perception::SightMarks::default(),
        impacts,
        pads,
        None,
        melee_radius,
        None,
        None,
        &mut Vec::new(),
        &mut crate::battle::NoopTimer,
    );
}

/// Suppression pads matching `MoraleSystem::pads` for direct combat tests.
#[cfg(test)]
pub(crate) fn test_pads(units: &[Unit]) -> SuppressionPads {
    let specs = || {
        units
            .iter()
            .filter_map(|u| u.morale.as_ref().map(|m| m.spec))
    };
    SuppressionPads {
        shot: specs().map(|s| s.suppression_radius).fold(0.0, f64::max),
        blast: specs()
            .map(|s| consumables::BLAST_RADIUS * s.blast_suppression_radius_factor)
            .fold(0.0, f64::max),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_with_context<T: StepTimer>(
    units: &mut [Unit],
    spatial: &mut SpatialGrid,
    terrain: Terrain<'_>,
    rng: &mut u64,
    tick: u32,
    pre_observations: &[Vec<perception::Sighting>],
    moved: &[bool],
    observations: &mut [Vec<perception::Sighting>],
    sight_marks: &mut perception::SightMarks,
    impacts: &mut Vec<ImpactEvent>,
    pads: SuppressionPads,
    morale: Option<&mut crate::morale::MoraleSystem>,
    melee_radius: f64,
    formations: Option<&mut crate::formations::FormationSystem>,
    mounts: Option<&mut crate::mounts::MountSystem>,
    compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
    timer: &mut T,
) {
    let mut near_misses = Vec::new();
    let mut suppression_scratch = Vec::new();
    if moved.iter().any(|&m| m) {
        spatial.rebuild(units);
    }
    perception::refresh_post_movement(
        units,
        spatial,
        terrain,
        tick,
        pre_observations,
        moved,
        sight_marks,
        observations,
    );
    for (u, seen) in units.iter_mut().zip(observations.iter()) {
        if let Some(freshest) = seen.iter().map(|s| s.observed_tick).max() {
            u.perception.last_contact = u.perception.last_contact.max(freshest);
        }
    }
    timer.mark_post_perception();
    for u in units.iter_mut() {
        if u.can_act() {
            u.combat.tick_cooldowns();
            if u.melee.strike_cooldown > 0 {
                u.melee.strike_cooldown -= 1;
            }
        }
    }
    // Close-combat contact on post-movement positions; skipped when no unit can strike.
    // Newly contacted Broken units surrender immediately before pairing or combat actions (M1).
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
            units,
            spatial,
            terrain,
            observations,
            rng,
            tick,
            compliance_out,
        );
        f.fire_permissions()
    } else {
        &[]
    };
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
    let mut hits = Vec::new();
    let mut buddy_aids = Vec::new();
    let mut heals = vec![0.0_f64; units.len()];
    for (i, action) in actions.into_iter().enumerate() {
        let action = resolve_danger_close(action, i, &units[i], rng, compliance_out);
        match action {
            Some(Action::Medical(item)) => {
                if units[i].inventory.use_item_by_id(item).is_ok() {
                    units[i].combat.last_medical = Some(tick);
                    heals[i] = consumables::heal_amount(item);
                }
            }
            Some(Action::BuddyStabilize { item, patient_idx }) => {
                if units[i].inventory.use_item_by_id(item).is_ok() {
                    units[i]
                        .combat
                        .set_attack_cooldown((2.0 / crate::definitions::STEP) as u32);
                    buddy_aids.push((i, patient_idx));
                }
            }
            Some(Action::Water(item)) => {
                if units[i].inventory.use_item_by_id(item).is_ok() {
                    units[i].sustainment.hydration =
                        (units[i].sustainment.hydration + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Ration(item)) => {
                if units[i].inventory.use_item_by_id(item).is_ok() {
                    units[i].sustainment.nutrition =
                        (units[i].sustainment.nutrition + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Grenade {
                item,
                target_idx,
                moving_multiplier,
            }) => {
                consumables::execute_grenade(
                    units,
                    i,
                    item,
                    target_idx,
                    moving_multiplier,
                    spatial,
                    terrain,
                    rng,
                    tick,
                    pads,
                    &mut suppression_scratch,
                    &mut hits,
                    impacts,
                );
            }
            Some(Action::Fire {
                entry_id,
                target,
                moving_multiplier,
                weapon,
                degraded_self_defense,
            }) => {
                aim::execute_fire(
                    FireRequest {
                        shooter_idx: i,
                        entry_id,
                        target,
                        moving_multiplier,
                        weapon,
                        degraded_self_defense,
                    },
                    &mut FireContext {
                        units,
                        spatial,
                        terrain,
                        rng,
                        tick,
                        pads,
                        near_misses: &mut near_misses,
                        suppression_scratch: &mut suppression_scratch,
                        hits: &mut hits,
                        impacts,
                    },
                );
            }
            Some(Action::DrawBlade(blade)) => {
                crate::melee::start_drawing(&mut units[i], blade, tick);
            }
            Some(Action::SheatheBlade(blade)) => {
                crate::melee::start_sheathing(&mut units[i], blade, tick);
            }
            Some(Action::Reload(plan)) => {
                crate::magazine::apply(&mut units[i], plan, tick);
            }
            Some(Action::FixBayonet { entry_id, bayonet }) => {
                crate::melee::start_fixing(&mut units[i], entry_id, bayonet, tick);
            }
            Some(Action::Strike { target_idx, free }) => {
                crate::melee::resolve_strike(
                    units, i, target_idx, free, rng, tick, &mut hits, impacts,
                );
            }
            Some(Action::DangerCloseFire { .. }) | None => {}
        }
    }
    if let Some(mount_sys) = mounts {
        mount_sys.step_combat(
            units,
            spatial,
            terrain,
            observations,
            rng,
            tick,
            pads,
            &mut near_misses,
            &mut suppression_scratch,
            &mut hits,
            impacts,
            compliance_out,
        );
    }
    crate::wounds::resolve_combat_effects(units, &hits, &heals, &buddy_aids, tick, rng);
    timer.mark_combat();
}

#[cfg(test)]
#[path = "combat_tests.rs"]
mod tests;
