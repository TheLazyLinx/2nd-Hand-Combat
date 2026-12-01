//! Post-movement perception refresh, per-tick item/weapon action execution, traced shots,
//! dispersed grenade blasts, impact event recording, and simultaneous damage.

use crate::{
    ballistics::{self, ShotParams},
    battle::StepTimer,
    consumables, dispersion,
    item_actions::Action,
    morale::{self, events::SuppressionPads},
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
        if u.vitals.hp > 0.0 {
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
    let actions = crate::item_actions::select(units, spatial, terrain, tick, observations);
    timer.mark_item_actions();
    let mut damage = vec![0.0; units.len()];
    // Heal amount per unit this tick (0.0 = none); legacy kits heal exactly `MEDICAL_HEAL`.
    let mut heals = vec![0.0_f64; units.len()];
    for (i, action) in actions.into_iter().enumerate() {
        match action {
            Some(Action::Medical(item)) => {
                let applied = units[i].inventory.use_item_by_id(item);
                debug_assert!(
                    applied.is_ok(),
                    "selected medical item should remain usable: {applied:?}"
                );
                if applied.is_ok() {
                    units[i].combat.last_medical = Some(tick);
                    heals[i] = consumables::heal_amount(item);
                }
            }
            Some(Action::Water(item)) => {
                let applied = units[i].inventory.use_item_by_id(item);
                debug_assert!(
                    applied.is_ok(),
                    "selected water item should remain usable: {applied:?}"
                );
                if applied.is_ok() {
                    units[i].sustainment.hydration =
                        (units[i].sustainment.hydration + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Ration(item)) => {
                let applied = units[i].inventory.use_item_by_id(item);
                debug_assert!(
                    applied.is_ok(),
                    "selected ration item should remain usable: {applied:?}"
                );
                if applied.is_ok() {
                    units[i].sustainment.nutrition =
                        (units[i].sustainment.nutrition + consumables::NEED_RESTORE).min(100.0);
                }
            }
            Some(Action::Grenade {
                item,
                target_idx,
                moving_multiplier,
            }) => {
                let aim_pos = units[target_idx].nav.position;
                let shooter_pos = units[i].nav.position;
                let shooter_id = units[i].placement.id;
                let shooter_faction = units[i].placement.faction;
                let marksmanship = units[i].def.marksmanship_moa;
                let applied = units[i].inventory.use_item_by_id(item);
                debug_assert!(
                    applied.is_ok(),
                    "selected grenade item should remain usable: {applied:?}"
                );
                if applied.is_ok() {
                    units[i].combat.set_attack_cooldown(
                        (consumables::GRENADE_COOLDOWN_SECONDS / crate::definitions::STEP) as u32,
                    );
                    units[i].combat.revealed_until = tick + crate::definitions::REVEAL_TICKS;
                    let sigma_ang = dispersion::total_sigma_rad(
                        consumables::GRENADE_THROW_DISPERSION_MOA,
                        marksmanship,
                        morale::shooter_modifiers(&units[i], moving_multiplier, tick),
                    );
                    let landing = ballistics::grenade_landing(
                        terrain,
                        aim_pos,
                        shooter_pos.distance(aim_pos),
                        sigma_ang,
                        rng,
                    );
                    let mut friendly_fire = false;
                    spatial.query_radius(landing, consumables::BLAST_RADIUS, |victim| {
                        let v_idx = victim.index();
                        if victim.position.distance(landing) <= consumables::BLAST_RADIUS
                            && ballistics::blast_reaches(
                                terrain,
                                landing,
                                victim.position,
                                units[v_idx].def,
                            )
                        {
                            damage[v_idx] += consumables::GRENADE_DAMAGE;
                            if !is_hostile(shooter_faction, victim.faction) {
                                friendly_fire = true;
                            }
                        }
                    });
                    if pads.blast > 0.0 {
                        morale::events::record_blast(
                            units,
                            spatial,
                            terrain,
                            landing,
                            pads.blast,
                            &mut suppression_scratch,
                        );
                    }
                    impacts.push(ImpactEvent {
                        tick,
                        shooter_id,
                        source: ImpactSource::Blast,
                        origin: Some(shooter_pos),
                        impact: landing,
                        kind: ImpactKind::Blast,
                        hit_unit_id: None,
                        friendly_fire,
                    });
                }
            }
            Some(Action::Fire {
                entry_id,
                target_idx,
                aim_height,
                moving_multiplier,
                weapon,
            }) => {
                let applied = crate::magazine::spend_round(&mut units[i], entry_id, weapon);
                debug_assert!(
                    applied.is_ok(),
                    "selected ammunition should remain available: {applied:?}"
                );
                if applied.is_ok() {
                    if crate::magazine::rounds_available(&units[i]) == 0 {
                        units[i].needs_decision = true;
                    }
                    units[i].combat.shots += 1;
                    units[i].combat.fire_target = Some((units[target_idx].placement.id, tick));
                    // `cooldown_multiplier` is exactly 1.0 without morale (legacy-identical ticks).
                    units[i].combat.set_weapon_cooldown(
                        entry_id,
                        (weapon.cooldown * morale::cooldown_multiplier(&units[i])
                            / crate::definitions::STEP) as u32,
                    );
                    units[i].combat.revealed_until = tick + crate::definitions::REVEAL_TICKS;
                    let sigma_rad = dispersion::total_sigma_rad(
                        weapon.dispersion_moa,
                        units[i].def.marksmanship_moa,
                        morale::shooter_modifiers(&units[i], moving_multiplier, tick),
                    );
                    let trace = ballistics::trace_shot(
                        units,
                        spatial,
                        terrain,
                        ShotParams {
                            shooter_idx: i,
                            aim_pos: units[target_idx].nav.position,
                            aim_height,
                            max_range: weapon.max_range,
                            sigma_rad,
                            suppression_pad: pads.shot,
                        },
                        rng,
                        &mut near_misses,
                    );
                    if pads.shot > 0.0 {
                        morale::events::record_shot(
                            units,
                            spatial,
                            terrain,
                            i,
                            &trace,
                            &near_misses,
                            pads.shot,
                            &mut suppression_scratch,
                        );
                    }
                    let (hit_unit_id, friendly_fire) = if let Some(victim_idx) = trace.hit_unit_idx
                    {
                        damage[victim_idx] += weapon.damage;
                        (
                            Some(units[victim_idx].placement.id),
                            !is_hostile(
                                units[i].placement.faction,
                                units[victim_idx].placement.faction,
                            ),
                        )
                    } else {
                        (None, false)
                    };
                    impacts.push(ImpactEvent {
                        tick,
                        shooter_id: units[i].placement.id,
                        source: ImpactSource::Shot,
                        origin: Some(units[i].nav.position),
                        impact: trace.impact,
                        kind: trace.kind,
                        hit_unit_id,
                        friendly_fire,
                    });
                }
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
                    units,
                    i,
                    target_idx,
                    free,
                    rng,
                    tick,
                    &mut damage,
                    impacts,
                );
            }
            None => {}
        }
    }
    for ((u, d), heal) in units.iter_mut().zip(damage).zip(heals) {
        let was_low = u.is_low_hp();
        if d > 0.0 {
            u.perception.last_contact = tick;
        }
        u.vitals.hp = (u.vitals.hp - d).max(0.0);
        if d > 0.0 && u.vitals.hp > 0.0 {
            morale::events::record_wound(u, d);
        }
        if u.vitals.hp > 0.0 && heal > 0.0 {
            u.vitals.hp = (u.vitals.hp + heal).min(u.vitals.max_hp);
        }
        if was_low != u.is_low_hp() {
            u.needs_decision = true;
        }
        if u.vitals.hp == 0.0 {
            u.combat.behavior = Behavior::Dead;
            u.perception.target = None;
            u.nav.goal = None;
        }
    }
    timer.mark_combat();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, movement, perception};

    fn soldier(id: u32, x: f64) -> Unit {
        let mut unit = Unit::new(UnitPlacement {
            id,
            faction: id - 1,
            definition_id: "infantry".into(),
            position: Point { x, y: 2.5 },
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: None,
        });
        unit.combat.behavior = Behavior::Engaging;
        unit.perception.target = Some(if id == 1 { 2 } else { 1 });
        unit
    }
    #[test]
    fn firing_reveal_does_not_change_other_shooters_visibility_in_the_same_tick() {
        let mut map = ArenaMap::flat(120, 6);
        map.surfaces.fill(Surface::Woodland);
        // 104 m through Woodland (x3 = 312 > 300 m spotting) hides unrevealed shooters.
        let mut units = vec![soldier(1, 2.5), soldier(2, 106.5)];
        units[1].combat.revealed_until = 100;
        let mut rng = 2;
        execute(&mut units, &map, &mut rng, 1);
        assert_eq!(units[0].combat.shots, 1);
        assert_eq!(units[1].combat.shots, 0);
        execute(&mut units, &map, &mut rng, 2);
        assert_eq!(units[1].combat.shots, 1);
    }
    #[test]
    fn firing_reveal_expires_on_simulation_tick_and_never_bypasses_solid_cover() {
        let mut map = ArenaMap::flat(120, 6);
        map.surfaces.fill(Surface::Woodland);
        let mut units = vec![soldier(1, 2.5), soldier(2, 106.5)];
        units[1].combat.revealed_until = 41;
        assert_eq!(perception::observe(&units, &map, 0, 40), Some(1));
        assert_eq!(perception::observe(&units, &map, 0, 41), None);
        map.obstacles.push(Obstacle {
            x: 50,
            y: 2,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
        assert_eq!(perception::observe(&units, &map, 0, 40), None);
    }
    #[test]
    fn movement_into_concealment_prevents_a_stale_target_from_being_shot() {
        let mut map = ArenaMap::flat(120, 6);
        for x in 4..110 {
            map.surfaces[2 * 120 + x] = Surface::Woodland;
        }
        // Open 1.5 m (2.5..4.0) + Woodland 99.48 m * 3 = 299.94 <= 300 m; one tick right exceeds 300 m.
        let mut units = vec![soldier(1, 2.5), soldier(2, 103.48)];
        assert_eq!(perception::observe(&units, &map, 0, 1), Some(1));
        units[1].nav.goal = Some(Point { x: 105.5, y: 2.5 });
        units[1].combat.behavior = Behavior::Advancing;
        movement::execute(&mut units, &map, 1);
        assert!(units[1].nav.position.x > 103.48);
        assert_eq!(perception::observe(&units, &map, 0, 1), None);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].combat.shots, 0);
        assert_eq!(units[1].vitals.hp, 100.0);
    }
    #[test]
    fn mutually_visible_lethal_shots_are_resolved_simultaneously() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        for u in &mut units {
            u.vitals.hp = crate::definitions::DAMAGE;
        }
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].vitals.hp, 0.0);
        assert_eq!(units[1].vitals.hp, 0.0);
        assert_eq!(units[0].combat.shots, 1);
        assert_eq!(units[1].combat.shots, 1);
    }
    #[test]
    fn grenade_cluster_damages_visible_enemies_and_spends_one() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5), soldier(3, 7.0)];
        units[2].placement.faction = 1;
        units[1].combat.set_attack_cooldown(10);
        units[2].combat.set_attack_cooldown(10);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].inventory.count("frag-grenade"), 1);
        assert_eq!((units[1].vitals.hp, units[2].vitals.hp), (60.0, 60.0));
        assert_eq!(units[0].inventory.count("rifle-ammo"), 55);
        assert_eq!(units[0].combat.weapons[0].loaded, 5);
    }
    #[test]
    fn dead_soldier_neither_progresses_needs_nor_consumes_supplies() {
        let map = ArenaMap::flat(16, 6);
        let mut dead = soldier(1, 2.5);
        dead.vitals.hp = 0.0;
        dead.sustainment.nutrition = 50.0;
        dead.sustainment.hydration = 50.0;
        let before = dead.inventory.snapshot();
        crate::sustainment::advance(&mut dead);
        execute(std::slice::from_mut(&mut dead), &map, &mut 2, 1);
        assert_eq!(dead.inventory.snapshot(), before);
        assert_eq!(
            (
                dead.sustainment.nutrition,
                dead.sustainment.hydration,
                dead.vitals.hp
            ),
            (50.0, 50.0, 0.0)
        );
    }
    #[test]
    fn grenade_safety_checks_all_allies_even_when_cluster_exists() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![
            soldier(1, 2.5),
            soldier(2, 6.5),
            soldier(3, 7.0),
            soldier(4, 7.5),
        ];
        units[2].placement.faction = 1;
        units[3].placement.faction = 0;
        for u in &mut units[1..] {
            u.combat.set_attack_cooldown(10);
        }
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].inventory.count("frag-grenade"), 2);
        assert_eq!(units[0].combat.shots, 1);
        assert_eq!(units[0].combat.weapons[0].loaded, 4);
        assert_eq!(units[0].inventory.count("rifle-ammo"), 55);
    }
    #[test]
    fn needs_action_precedes_a_valid_shot() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        units[0].sustainment.hydration = 50.0;
        units[1].combat.set_attack_cooldown(10);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].sustainment.hydration, 90.0);
        assert_eq!(units[0].inventory.count("water"), 1);
        assert_eq!(units[0].combat.shots, 0);
    }
    #[test]
    fn safe_medical_use_restores_health_and_interrupts_fallback() {
        let mut map = ArenaMap::flat(32, 6);
        map.obstacles.push(Obstacle {
            x: 15,
            y: 0,
            width: 1,
            height: 6,
            height_metres: 2.5,
        });
        let mut units = vec![soldier(1, 2.5), soldier(2, 29.5)];
        units[0].vitals.hp = 20.0;
        execute(&mut units, &map, &mut 2, 100);
        assert_eq!(units[0].vitals.hp, 45.0);
        assert_eq!(units[0].inventory.count("medical-supply"), 1);
        assert!(units[0].needs_decision);
    }
    #[test]
    fn empty_ammo_never_advances_rng_or_fires() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        while units[0].inventory.consume("rifle-ammo").is_ok() {}
        for w in &mut units[0].combat.weapons {
            w.loaded = 0;
        }
        units[0].doctrine.grenades.policy = GrenadePolicy::Never;
        units[1].combat.set_attack_cooldown(10);
        let mut rng = 2;
        execute(&mut units, &map, &mut rng, 1);
        assert_eq!(rng, 2);
        assert_eq!(units[0].combat.shots, 0);
        assert_eq!(units[1].vitals.hp, 100.0);
    }
    #[test]
    fn solid_cover_blocks_blast_to_hidden_victim() {
        let mut map = ArenaMap::flat(16, 6);
        map.obstacles.push(Obstacle {
            x: 7,
            y: 2,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.9), soldier(3, 8.1)];
        units[2].placement.faction = 1;
        units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
        units[1].combat.set_attack_cooldown(10);
        units[2].combat.set_attack_cooldown(10);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[1].vitals.hp, 60.0);
        assert_eq!(units[2].vitals.hp, 100.0);
    }
    #[test]
    fn committed_medical_supply_is_spent_if_simultaneous_shot_kills() {
        let map = ArenaMap::flat(32, 6);
        // Unit 0 (test-scout, 18 m sight) is out of contact with unit 1 (infantry, 300 m sight) at 25 m,
        // so unit 0 commits its medical supply on the same tick unit 1 shoots and kills it.
        let mut killed_while_treating = 0usize;
        for seed in 1..=30_u64 {
            let mut patient = Unit::new(UnitPlacement {
                id: 1,
                faction: 0,
                definition_id: "test-scout".into(),
                position: Point { x: 2.5, y: 2.5 },
                doctrine: catalog().default_doctrine.into(),
                group: None,
                loadout: Some(UnitLoadout::Inline {
                    entries: vec![LoadoutEntry {
                        item_id: "medical-supply".into(),
                        quantity: 2,
                    }],
                }),
            });
            patient.combat.behavior = Behavior::Engaging;
            patient.vitals.hp = 20.0;
            patient.doctrine.medical.safe_seconds = 0.0;
            let shooter = soldier(2, 27.5);
            let mut units = vec![patient, shooter];
            let mut rng = seed;
            let mut impacts = Vec::new();
            execute_recording(&mut units, &map, &mut rng, 1, &mut impacts);
            assert_eq!(units[0].inventory.count("medical-supply"), 1);
            assert_eq!(units[1].combat.shots, 1);
            if impacts.iter().any(|ev| ev.hit_unit_id == Some(1)) {
                assert_eq!(units[0].vitals.hp, 0.0);
                killed_while_treating += 1;
            } else {
                assert_eq!(units[0].vitals.hp, 45.0);
            }
        }
        assert!(
            killed_while_treating > 0,
            "expected at least one seeded simultaneous shot to hit and kill the treating soldier"
        );
    }
    #[test]
    fn low_health_treats_under_fire_but_out_of_contact_waits() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        units[0].vitals.hp = 40.0;
        units[0].doctrine.medical.policy = MedicalPolicy::LowHealth;
        units[1].combat.set_attack_cooldown(10);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[0].vitals.hp, 65.0);
        assert_eq!(units[0].inventory.count("medical-supply"), 1);
        units[0].vitals.hp = 40.0;
        units[0].combat.last_medical = None;
        units[0].doctrine.medical.policy = MedicalPolicy::OutOfContact;
        execute(&mut units, &map, &mut 2, 2);
        assert_eq!(units[0].vitals.hp, 40.0);
        assert_eq!(units[0].inventory.count("medical-supply"), 1);
    }
    #[test]
    fn out_of_contact_does_not_treat_above_threshold_and_obeys_cooldown() {
        let mut map = ArenaMap::flat(32, 6);
        map.obstacles.push(Obstacle {
            x: 15,
            y: 0,
            width: 1,
            height: 6,
            height_metres: 2.5,
        });
        let mut units = vec![soldier(1, 2.5), soldier(2, 29.5)];
        units[0].vitals.hp = 51.0;
        execute(&mut units, &map, &mut 2, 100);
        assert_eq!(units[0].inventory.count("medical-supply"), 2);
        units[0].vitals.hp = 40.0;
        execute(&mut units, &map, &mut 2, 101);
        assert_eq!(units[0].vitals.hp, 65.0);
        units[0].vitals.hp = 40.0;
        execute(&mut units, &map, &mut 2, 102);
        assert_eq!(units[0].vitals.hp, 40.0);
        assert_eq!(units[0].inventory.count("medical-supply"), 1);
    }
    #[test]
    fn blast_reaches_unseen_victim_through_vegetation() {
        let mut map = ArenaMap::flat(16, 6);
        map.surfaces.fill(Surface::Woodland);
        // Use 14 m spotting test-dummy so victim 1 at 4 m (cost 12) is seen while victim 2 at 5 m (cost 15) is hidden inside blast radius.
        let dummy = |id: u32, x: f64| {
            let mut u = Unit::new(UnitPlacement {
                id,
                faction: if id == 1 { 0 } else { 1 },
                definition_id: "test-dummy".into(),
                position: Point { x, y: 2.5 },
                doctrine: catalog().default_doctrine.into(),
                group: None,
                loadout: None,
            });
            u.combat.behavior = Behavior::Engaging;
            u.perception.target = Some(if id == 1 { 2 } else { 1 });
            u
        };
        let mut units = vec![dummy(1, 2.5), dummy(2, 6.5), dummy(3, 7.5)];
        units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
        units[1].combat.set_attack_cooldown(10);
        units[2].combat.set_attack_cooldown(10);
        assert_eq!(perception::observe_all(&units, &map, 0, 1), vec![1]);
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!(units[1].vitals.hp, 60.0);
        assert_eq!(units[2].vitals.hp, 60.0);
    }
    #[test]
    fn grenade_and_rifle_resolve_simultaneously() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        units[0].vitals.hp = 20.0;
        units[1].vitals.hp = 40.0;
        units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
        units[1].doctrine.grenades.policy = GrenadePolicy::Never;
        execute(&mut units, &map, &mut 2, 1);
        assert_eq!((units[0].vitals.hp, units[1].vitals.hp), (0.0, 0.0));
        assert_eq!(units[0].inventory.count("frag-grenade"), 1);
        assert_eq!(units[1].combat.shots, 1);
    }
    #[test]
    fn moving_behaviors_require_fire_while_moving_for_rifle_and_grenades() {
        let map = ArenaMap::flat(16, 6);
        for behavior in [
            Behavior::Advancing,
            Behavior::FallingBack,
            Behavior::Investigating,
        ] {
            // Default off: neither rifle nor grenade attacks while moving.
            let mut off = vec![soldier(1, 2.5), soldier(2, 6.5)];
            off[0].combat.behavior = behavior.clone();
            off[0].doctrine.fire_while_moving = false;
            off[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
            off[1].combat.set_attack_cooldown(10);
            execute(&mut off, &map, &mut 2, 1);
            assert_eq!(off[0].combat.shots, 0, "{behavior:?} off should not fire");
            assert_eq!(
                off[0].inventory.count("frag-grenade"),
                2,
                "{behavior:?} off should not throw grenade"
            );

            // Enabled: throws grenade when policy matches, or fires rifle when grenades disabled.
            let mut on_grenade = vec![soldier(1, 2.5), soldier(2, 6.5)];
            on_grenade[0].combat.behavior = behavior.clone();
            on_grenade[0].doctrine.fire_while_moving = true;
            on_grenade[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
            on_grenade[1].combat.set_attack_cooldown(10);
            execute(&mut on_grenade, &map, &mut 2, 1);
            assert_eq!(
                on_grenade[0].inventory.count("frag-grenade"),
                1,
                "{behavior:?} on should allow grenade"
            );

            let mut on_rifle = vec![soldier(1, 2.5), soldier(2, 6.5)];
            on_rifle[0].combat.behavior = behavior.clone();
            on_rifle[0].doctrine.fire_while_moving = true;
            on_rifle[0].doctrine.grenades.policy = GrenadePolicy::Never;
            on_rifle[1].combat.set_attack_cooldown(10);
            execute(&mut on_rifle, &map, &mut 2, 1);
            assert_eq!(
                on_rifle[0].combat.shots, 1,
                "{behavior:?} on should allow rifle fire"
            );
        }
    }

    #[test]
    fn combat_ticks_cooldowns_independently_of_movement() {
        let map = ArenaMap::flat(16, 6);
        let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
        units[0].doctrine.grenades.policy = GrenadePolicy::Never;
        units[0].combat.set_attack_cooldown(2);
        units[1].combat.set_attack_cooldown(10);
        let mut rng = 2;
        execute(&mut units, &map, &mut rng, 1);
        assert_eq!(units[0].combat.shots, 0);
        assert_eq!(units[0].combat.action_cooldown, 1);
        execute(&mut units, &map, &mut rng, 2);
        assert_eq!(units[0].combat.shots, 1);
    }

    #[test]
    fn rifle_skips_covered_nearest_enemy_and_breaks_ties_by_distance_then_id() {
        let mut map = ArenaMap::flat(16, 12);
        // 1.45 m parapet allows eye-height (1.6 m) sight while blocking muzzle (1.4 m) and all target heights.
        map.obstacles.push(Obstacle {
            x: 5,
            y: 4,
            width: 1,
            height: 1,
            height_metres: 1.45,
        });
        let mut shooter = soldier(1, 2.5);
        shooter.nav.position = Point { x: 2.5, y: 4.5 };
        shooter.placement.faction = 0;
        shooter.doctrine.grenades.policy = GrenadePolicy::Never;

        let mut covered = soldier(2, 7.5);
        covered.nav.position = Point { x: 7.5, y: 4.5 };
        covered.placement.faction = 1;
        covered.combat.set_attack_cooldown(10);

        // Two equidistant exposed enemies (distance 7.0 m > covered 5.0 m): ID 3 must be chosen over ID 4.
        let mut exposed_low_id = soldier(3, 2.5);
        exposed_low_id.nav.position = Point { x: 2.5, y: 11.5 };
        exposed_low_id.placement.faction = 1;
        exposed_low_id.combat.set_attack_cooldown(10);

        let mut exposed_high_id = soldier(4, 2.5);
        exposed_high_id.nav.position = Point { x: 2.5, y: 11.5 };
        exposed_high_id.placement.faction = 1;
        exposed_high_id.combat.set_attack_cooldown(10);

        let mut units = vec![shooter, covered, exposed_low_id, exposed_high_id];
        let mut rng = 2; // first roll hits on exposure=1.0
        execute(&mut units, &map, &mut rng, 1);
        assert_eq!(units[0].combat.shots, 1);
        assert_eq!(units[1].vitals.hp, 100.0);
        assert_eq!(units[2].vitals.hp, 100.0 - crate::definitions::DAMAGE);
        assert_eq!(units[3].vitals.hp, 100.0);
    }
}
