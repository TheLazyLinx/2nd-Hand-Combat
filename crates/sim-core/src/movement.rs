//! Executes per-tick unit movement along cached routes and records which units changed position. A
//! man standing still may shuffle a step aside to shoot past a friend (ADR 0019 §4). A man whose
//! new route has to wait for the next tick (`navigation::RouteBudget`) carries on as he was.

use crate::{
    navigation::{RouteRequest, SearchScratch},
    terrain::Terrain,
    types::*,
    unit::{ThreatInfo, Unit},
};

pub(crate) fn execute_with(
    units: &mut [Unit],
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats: &mut Vec<ThreatInfo>,
    tick: u32,
    speed_multipliers: &[f64],
    moved: &mut [bool],
) {
    // Each man moves on his own account, so whom the tick starts with decides only who has to wait.
    let first = scratch.budget.start_tick(units.len());
    for idx in (first..units.len()).chain(0..first) {
        let (u, has_moved) = (&mut units[idx], &mut moved[idx]);
        *has_moved = false;
        u.nav.movement_multiplier = 0.0;
        let side_step = u.nav.side_step.take();
        if !u.can_act() || crate::wounds::dressing::stays_beside_patient(u) {
            continue;
        }
        let start = u.nav.position;
        // Routing soldiers always flee along protected routes (ADR 0014); otherwise an order's
        // route preference, else doctrine.
        let preference = match u.combat.behavior {
            Behavior::Routing => RoutePreference::Protected,
            // Charges run straight at the enemy (ADR 0015 §8).
            Behavior::Charging => RoutePreference::Fastest,
            _ => u
                .nav
                .route_preference
                .unwrap_or(u.doctrine.route_preference),
        };
        if let Some(goal) = u.nav.goal {
            let routing = u.combat.behavior == Behavior::Routing;
            if routing {
                crate::morale::routing_threats(u, threats);
            } else {
                u.perception.fill_threats(threats);
            }
            // A routing soldier follows its planned route; the routing decision replans it.
            if !(routing && u.nav.route.is_following(goal)) {
                let allow_threat_replan = u.def.tactics.reposition_sample_spacing <= 0.0
                    || crate::schedule::due(
                        u.placement.id,
                        tick,
                        crate::definitions::TUNING.decision_interval_ticks,
                    );
                let planned = u.nav.route.prepare_with(
                    terrain,
                    scratch,
                    RouteRequest {
                        from: u.nav.position,
                        goal,
                        unit_def: u.def,
                        threats: threats.as_slice(),
                        preference,
                        revealed: tick < u.combat.revealed_until,
                        allow_threat_replan,
                    },
                );
                if !planned {
                    scratch.budget.refuse(idx);
                }
            }
            let mut budget = crate::definitions::STEP
                * u.inventory.load_factor()
                * u.needs_factor()
                * crate::morale::movement_factor(u, tick)
                * crate::wounds::movement_factor(u);
            let form_mult = speed_multipliers.get(idx).copied().unwrap_or(1.0);
            if form_mult != 1.0 {
                budget *= form_mult;
            }
            u.nav.position = u
                .nav
                .route
                .advance_t(terrain, u.nav.position, budget, u.def.speed);
            // Catch-up pace adds mild extra exertion (0.3x walk rate on top of base 1.0x -> 1.3x).
            if form_mult > 1.0 && u.nav.position != start {
                if let Some(m) = u.morale.as_mut() {
                    m.exertion = (m.exertion
                        + 0.3 * m.spec.exertion_walk_per_second * crate::definitions::STEP)
                        .min(100.0);
                }
            }
            if u.combat.behavior == Behavior::Investigating
                && u.nav.position.distance(goal)
                    < crate::definitions::TUNING.advance_arrive_distance
            {
                u.perception.mark_primary_investigated();
                u.nav.goal = None;
                u.nav.route.clear();
            }
        } else {
            u.nav.route.clear();
            if let Some(to) = side_step.filter(|&to| !crate::map::blocked_t(terrain, to)) {
                let pace = crate::definitions::STEP
                    * u.def.speed
                    * crate::morale::movement_factor(u, tick)
                    * crate::wounds::movement_factor(u);
                let left = start.distance(to);
                u.nav.position = if left <= pace {
                    to
                } else {
                    // A step begun is finished, unless he is sent somewhere meanwhile.
                    u.nav.side_step = Some(to);
                    crate::map::point(start, to, pace / left)
                };
            }
        }
        let dist = u.nav.position.distance(start);
        *has_moved = u.nav.position != start;
        u.nav.movement_multiplier = if dist > 1e-9 {
            dist / (u.def.speed * crate::definitions::STEP)
        } else {
            0.0
        };
    }
}

#[cfg(test)]
#[path = "movement_test_support.rs"]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_readout_tracks_distance_actually_travelled_in_tick() {
        let map = ArenaMap::flat(5, 5);
        let start = Point { x: 2.5, y: 2.5 };
        let mut u = Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: start,
            doctrine: crate::definitions::catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        u.nav.goal = Some(Point { x: 2.53, y: 2.5 });
        execute(std::slice::from_mut(&mut u), &map, 1);
        assert!((u.nav.position.x - 2.53).abs() < 1e-8);
        let expected_mult = 0.03 / (u.def.speed * crate::definitions::STEP);
        assert!((u.nav.movement_multiplier - expected_mult).abs() < 1e-8);
    }
    #[test]
    fn terrain_load_and_shortage_factors_compose_in_actual_movement() {
        let mut map = ArenaMap::flat(8, 5);
        map.surfaces.fill(Surface::Mud);
        let mut unit = Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: Point { x: 1.5, y: 2.5 },
            doctrine: crate::definitions::catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        unit.nav.goal = Some(Point { x: 6.5, y: 2.5 });
        let start = unit.nav.position;
        execute(std::slice::from_mut(&mut unit), &map, 1);
        // After filling the 8-round tube at start: 9,244 g / 20,000 g and 6,080 mL / 15,000 mL -> load_factor = 0.82365.
        let expected = unit.def.speed * crate::definitions::STEP * 0.6 * 0.82365;
        assert!((unit.nav.position.distance(start) - expected).abs() < 1e-8);

        let mut deprived = unit.clone();
        deprived.sustainment.nutrition = 0.0;
        deprived.sustainment.hydration = 0.0;
        let start = unit.nav.position;
        execute(std::slice::from_mut(&mut unit), &map, 2);
        execute(std::slice::from_mut(&mut deprived), &map, 2);
        assert!(
            (deprived.nav.position.distance(start) - unit.nav.position.distance(start) * 0.6).abs()
                < 1e-8
        );

        let mut lighter = unit.clone();
        lighter.inventory.use_item("water").unwrap();
        let start = unit.nav.position;
        execute(std::slice::from_mut(&mut unit), &map, 3);
        execute(std::slice::from_mut(&mut lighter), &map, 3);
        assert!(lighter.nav.position.distance(start) > unit.nav.position.distance(start));
    }

    #[test]
    fn movement_does_not_tick_combat_cooldowns() {
        let map = ArenaMap::flat(5, 5);
        let mut u = Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: crate::definitions::catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        u.combat.set_attack_cooldown(3);
        execute(std::slice::from_mut(&mut u), &map, 1);
        assert_eq!(u.combat.action_cooldown, 3);
    }

    #[test]
    fn a_step_to_the_side_once_begun_is_finished() {
        let map = ArenaMap::flat(20, 20);
        let at = Point { x: 5.5, y: 5.5 };
        let to = Point { x: 5.5, y: 6.3 };
        let man = crate::test_builders::hold_soldier(1, 0, "fr-infantry-1914", at, None);
        let mut units = vec![Unit::new(man)];
        units[0].nav.side_step = Some(to);
        for tick in 0..40 {
            execute(&mut units, &map, tick);
        }
        assert_eq!(units[0].nav.position, to);
        assert_eq!(units[0].nav.side_step, None);
    }
}
