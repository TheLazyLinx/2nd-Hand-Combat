//! Tactical doctrine evaluation coordinator: gathers typed proposals from per-behaviour modules
//! (`fallback`, `engage`, `reposition`, `investigate`, `patrol`) without mutating world state.
//!
//! Invariant: decisions read only immutable unit perception/memory/doctrine, faction patrol
//! direction, and terrain queries; `battle.rs` applies the returned `Decision` intention.

mod charge;
mod engage;
pub(crate) mod fallback;
mod investigate;
mod mission;
mod patrol;
mod reposition;

use crate::{
    navigation::{Route, SearchParams, SearchScratch},
    terrain::Terrain,
    types::*,
    unit::{ThreatInfo, Unit},
};

#[cfg(test)]
use crate::terrain::TerrainCache;

pub(crate) struct DecisionInput<'a> {
    pub unit: &'a Unit,
    pub visible_enemy: Option<ThreatInfo>,
    pub allies: &'a [Point],
    pub tick: u32,
    pub visible_enemy_revealed: bool,
    /// Optional 1914 squad formation / initiative directive (ADR 0018); `None` for `Loose`/ungrouped.
    pub formation: Option<crate::formations::FormationDirective>,
    /// Optional delivered Officer Mode order directive (ADR 0021 Part B); `None` outside Officer Mode.
    pub order: Option<crate::orders::OrderDirective>,
    /// Optional crew-served emplaced weapon directive (ADR 0022); `None` when not crewing a mount.
    pub mount: Option<crate::mounts::MountDirective>,
}

/// A gated-or-not proposal with any active disobedience it carries (ADR 0024 §4).
pub(crate) struct DecisionOutcome {
    pub decision: Decision,
    pub disobedience: Option<ComplianceEventKind>,
    /// A pinned soldier carrying out an order he settled to obey: `battle.rs` skips the morale
    /// gate's pin hold for this proposal.
    pub pin_overridden: bool,
}

impl DecisionOutcome {
    fn gated(decision: Decision, disobedience: Option<ComplianceEventKind>) -> Self {
        Self {
            decision,
            disobedience,
            pin_overridden: false,
        }
    }
}

pub(crate) struct Decision {
    pub behavior: Behavior,
    pub goal: Option<Point>,
    pub fallback_goal: Option<Point>,
    pub patrol_index: usize,
    pub route: Option<Route>,
    /// Order route preference movement plans with instead of doctrine (`orders/directive.rs`).
    pub route_preference: Option<RoutePreference>,
    pub mark_investigated: bool,
}

impl Decision {
    pub(crate) fn hold(
        behavior: Behavior,
        fallback_goal: Option<Point>,
        patrol_index: usize,
    ) -> Self {
        Self {
            behavior,
            goal: None,
            fallback_goal,
            patrol_index,
            route: None,
            route_preference: None,
            mark_investigated: false,
        }
    }

    pub(crate) fn move_to(
        behavior: Behavior,
        goal: Point,
        fallback_goal: Option<Point>,
        patrol_index: usize,
        route: Option<Route>,
    ) -> Self {
        Self {
            behavior,
            goal: Some(goal),
            fallback_goal,
            patrol_index,
            route,
            route_preference: None,
            mark_investigated: false,
        }
    }
}

pub(crate) struct DecisionContext<'a> {
    pub input: &'a DecisionInput<'a>,
    pub terrain: Terrain<'a>,
    pub patrol_direction: PatrolDirection,
    pub threat: Option<ThreatInfo>,
    pub threats: &'a [ThreatInfo],
    pub preference: RoutePreference,
    pub revealed: bool,
}

impl<'a> DecisionContext<'a> {
    pub(crate) fn search_params(&self) -> SearchParams<'a> {
        SearchParams {
            start: self.input.unit.nav.position,
            unit_def: self.input.unit.def,
            threats: self.threats,
            preference: self.preference,
            revealed: self.revealed,
            coarse_risk: false,
        }
    }
}

/// The threats a position or withdrawal candidate is scored against: all known, or the nearest
/// `reposition_threat_limit` (ADR 0016 §7 Option P).
pub(super) fn scored_threats<'a>(ctx: &DecisionContext<'a>) -> std::borrow::Cow<'a, [ThreatInfo]> {
    let me = ctx.input.unit;
    let limit = me.def.tactics.reposition_threat_limit;
    if limit == 0 || ctx.threats.len() <= limit {
        return std::borrow::Cow::Borrowed(ctx.threats);
    }
    let pos = me.nav.position;
    let mut nearest = ctx.threats.to_vec();
    // Stable: ties keep memory order (by enemy ID).
    nearest.sort_by(|a, b| {
        a.position
            .distance(pos)
            .total_cmp(&b.position.distance(pos))
    });
    nearest.truncate(limit);
    std::borrow::Cow::Owned(nearest)
}

/// Clamped integer cell bounds `[x0..=x1] × [y0..=y1]` covering all cell centers within `radius`.
pub(crate) fn grid_window(map: &ArenaMap, center: Point, radius: f64) -> (u32, u32, u32, u32) {
    let x0 = (center.x - radius).floor().max(0.0) as u32;
    let x1 = (center.x + radius)
        .floor()
        .clamp(0.0, (map.width - 1) as f64) as u32;
    let y0 = (center.y - radius).floor().max(0.0) as u32;
    let y1 = (center.y + radius)
        .floor()
        .clamp(0.0, (map.height - 1) as f64) as u32;
    (x0, x1, y0, y1)
}

#[cfg(test)]
pub(crate) fn decide(
    input: &DecisionInput<'_>,
    map: &ArenaMap,
    patrol_direction: PatrolDirection,
) -> Decision {
    let cache = TerrainCache::new(map);
    let mut scratch = SearchScratch::new(cache.width, cache.height);
    let mut threats = Vec::new();
    decide_with(
        input,
        cache.view(map),
        &mut scratch,
        &mut threats,
        patrol_direction,
    )
}

#[cfg(test)]
pub(crate) fn decide_with(
    input: &DecisionInput<'_>,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats_buf: &mut Vec<ThreatInfo>,
    patrol_direction: PatrolDirection,
) -> Decision {
    decide_with_compliance(input, terrain, scratch, threats_buf, patrol_direction).decision
}

pub(crate) fn decide_with_compliance(
    input: &DecisionInput<'_>,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats_buf: &mut Vec<ThreatInfo>,
    patrol_direction: PatrolDirection,
) -> DecisionOutcome {
    let me = input.unit;
    let threat = input.visible_enemy.or_else(|| {
        me.perception.primary().map(|m| ThreatInfo {
            position: m.position,
            def: m.def,
        })
    });
    me.perception.fill_threats(threats_buf);
    let fallback_threat = threat;
    let threats = if threats_buf.is_empty() {
        fallback_threat.as_slice()
    } else {
        threats_buf.as_slice()
    };
    let ctx = DecisionContext {
        input,
        terrain,
        patrol_direction,
        threat,
        threats,
        preference: me.doctrine.route_preference,
        revealed: input.tick < me.combat.revealed_until,
    };

    // Explicit FallBackRally order overrides doctrine fallback and disengages cleanly (ADR 0021 §4).
    if let Some(order) = input.order {
        if matches!(order.payload, OrderPayload::FallBackRally { .. }) {
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome::gated(decision, prop.disobedience);
            }
        }
    }
    // Direct CommanderSelf movement overrides wounded auto-fallback unless locked in melee.
    if let Some(order) = input.order {
        if order.is_commander_self && !me.melee.contact {
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome::gated(decision, prop.disobedience);
            }
        }
    }
    if let Some(decision) = fallback::propose(&ctx, scratch) {
        return DecisionOutcome::gated(decision, None);
    }
    // Soldiers in close-combat contact stand and fight unless withdrawing (ADR 0015 §3).
    if me.melee.contact {
        return DecisionOutcome::gated(
            Decision::hold(Behavior::Melee, None, me.nav.patrol_index),
            None,
        );
    }
    // Crewmen assigned to an emplaced heavy MG stay on their mount or drag it when relocating (ADR 0022).
    if let Some(md) = input.mount {
        if let Some(dest) = md.move_to {
            return DecisionOutcome::gated(
                Decision::move_to(Behavior::Advancing, dest, None, me.nav.patrol_index, None),
                None,
            );
        }
        if md.hold {
            let beh = if input.visible_enemy.is_some() {
                Behavior::Engaging
            } else {
                Behavior::Defending
            };
            return DecisionOutcome::gated(Decision::hold(beh, None, me.nav.patrol_index), None);
        }
    }
    // Delivered squad/voice maneuver orders inject before formation/doctrine proposals and before
    // `morale::gate` in `battle.rs` (ADR 0021 §7, ADR 0024 §4). A pinned soldier who settled to
    // obey carries the order out (including formation slot tracking) past the gate's pin hold.
    let mut pin_overridden = false;
    if let Some(order) = input.order {
        if !order.is_commander_self && !matches!(order.payload, OrderPayload::FallBackRally { .. })
        {
            pin_overridden = crate::orders::order_lifts_pin(me, order, ctx.threat, terrain);
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome {
                    decision,
                    disobedience: prop.disobedience,
                    pin_overridden,
                };
            }
        }
    }
    DecisionOutcome {
        decision: decide_doctrine(&ctx, scratch),
        disobedience: None,
        pin_overridden,
    }
}

fn decide_doctrine(ctx: &DecisionContext<'_>, scratch: &mut SearchScratch) -> Decision {
    let input = ctx.input;
    let me = input.unit;
    if let Some(form) = input.formation {
        // Low-initiative leaderless/out-of-voice/succession stall: hold ground, self-defence only (ADR 0018 §5).
        if form.hold_in_place {
            let behavior = if input.visible_enemy.is_some_and(|e| {
                me.nav.position.distance(e.position) <= me.effective_engagement_distance()
            }) {
                Behavior::Engaging
            } else if ctx.threat.is_some() {
                Behavior::Defending
            } else {
                Behavior::Searching
            };
            return Decision::hold(behavior, None, me.nav.patrol_index);
        }
        // Low-initiative followers only initiate a charge when their leader is charging/in melee.
        if !form.wait_on_leader || form.leader_charging {
            if let Some(decision) = charge::propose(ctx) {
                return decision;
            }
        }
        // Non-Loose follower anchored to its leader's formation slot (ADR 0018 §2–§3).
        if let Some(slot) = form.slot {
            let slot_dist = me.nav.position.distance(slot);
            if form.leader_moving {
                if slot_dist > 0.6 {
                    let beh = if ctx.threat.is_some() {
                        Behavior::Advancing
                    } else {
                        Behavior::Searching
                    };
                    return Decision::move_to(beh, slot, None, me.nav.patrol_index, None);
                }
                let beh = if input.visible_enemy.is_some_and(|e| {
                    me.nav.position.distance(e.position) <= me.effective_engagement_distance()
                }) {
                    Behavior::Engaging
                } else if ctx.threat.is_some() {
                    Behavior::Defending
                } else {
                    Behavior::Searching
                };
                return Decision::hold(beh, None, me.nav.patrol_index);
            }
            let stationary_tol = if form.formation_over_cover {
                crate::formations::FORMATION_OVER_COVER_RADIUS_M
            } else {
                me.def
                    .tactics
                    .reposition_radius
                    .min(crate::formations::FORMATION_LOCAL_COVER_RADIUS_M)
            };
            if slot_dist > stationary_tol {
                let beh = if ctx.threat.is_some() {
                    Behavior::Advancing
                } else {
                    Behavior::Searching
                };
                return Decision::move_to(beh, slot, None, me.nav.patrol_index, None);
            }
            if let Some(decision) = reposition::propose(ctx, scratch) {
                if mission::allows(ctx, &decision) {
                    return decision;
                }
            }
            if slot_dist > 0.6 && input.visible_enemy.is_none() {
                let beh = if ctx.threat.is_some() {
                    Behavior::Advancing
                } else {
                    Behavior::Searching
                };
                return Decision::move_to(beh, slot, None, me.nav.patrol_index, None);
            }
            let beh = if input.visible_enemy.is_some_and(|e| {
                me.nav.position.distance(e.position) <= me.effective_engagement_distance()
            }) {
                Behavior::Engaging
            } else if ctx.threat.is_some() {
                Behavior::Defending
            } else {
                Behavior::Searching
            };
            return Decision::hold(beh, None, me.nav.patrol_index);
        }
    } else if let Some(decision) = charge::propose(ctx) {
        return decision;
    }
    // Mission filter (schema v5): `patrol` accepts everything; `hold` rejects goals that leave
    // the placement radius and falls through to the next proposer.
    if let Some(decision) = engage::propose(ctx, scratch) {
        if mission::allows(ctx, &decision) {
            return decision;
        }
    }
    if let Some(decision) = reposition::propose(ctx, scratch) {
        if mission::allows(ctx, &decision) {
            return decision;
        }
    }
    let mut mark_investigated = false;
    // The morale gate turns any investigation by a Pinned soldier into a Pinned hold and drops
    // `mark_investigated`, so the (costly) search is skipped: outcomes are unchanged.
    let pinned = me
        .morale
        .as_ref()
        .is_some_and(|m| m.kind() == MoraleStateKind::Pinned);
    let investigation = if pinned {
        investigate::InvestigateOutcome::None
    } else {
        investigate::propose(ctx, scratch)
    };
    match investigation {
        investigate::InvestigateOutcome::Decision(decision) => {
            if mission::allows(ctx, &decision) {
                return decision;
            }
        }
        investigate::InvestigateOutcome::Unreachable => mark_investigated = true,
        investigate::InvestigateOutcome::None => {}
    }
    let mut decision = mission::hold_position(ctx).unwrap_or_else(|| patrol::propose(ctx));
    decision.mark_investigated = mark_investigated;
    decision
}

#[cfg(test)]
mod acceptance_tests {
    use super::*;
    use crate::{definitions::catalog, map};
    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }
    fn arena() -> ArenaMap {
        ArenaMap::flat(16, 12)
    }
    fn unit(at: Point) -> Unit {
        Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: at,
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        })
    }
    fn choose(unit: &Unit, map: &ArenaMap, enemy: Option<Point>) -> Decision {
        let def = crate::definitions::default_unit_spec();
        decide(
            &DecisionInput {
                unit,
                visible_enemy: enemy.map(|position| ThreatInfo { position, def }),
                allies: &[],
                tick: 1,
                visible_enemy_revealed: false,
                formation: None,
                order: None,
                mount: None,
            },
            map,
            PatrolDirection::Forward,
        )
    }
    #[test]
    fn blocked_straight_approach_selects_a_reachable_firing_position() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 6,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
        let mut u = unit(p(2.5, 5.5));
        u.doctrine.engagement_distance = 4.0;
        let enemy = p(10.5, 5.5);
        let d = choose(&u, &map, Some(enemy));
        let goal = d.goal.unwrap();
        assert!(!map::blocked(&map, goal));
        assert!(goal.distance(enemy) <= 4.0);
        let mut route = d.route.unwrap();
        let mut pos = u.nav.position;
        for _ in 0..200 {
            pos = route.advance(&map, pos, 0.05);
        }
        assert!(pos.distance(goal) < 0.001);
        assert!(map::shot_fraction(&map, pos, enemy) > 0.0);
    }
    #[test]
    fn investigation_moves_to_an_opening_after_sight_loss() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 7,
            y: 2,
            width: 1,
            height: 8,
            height_metres: 2.5,
        });
        let mut u = unit(p(5.5, 5.5));
        let enemy = p(9.5, 5.5);
        u.perception.remember_for_test(enemy, 0);
        let d = choose(&u, &map, None);
        let goal = d.goal.unwrap();
        assert_ne!(goal, enemy);
        assert!(map::detectable(&map, goal, enemy, false));
        let mut route = d.route.unwrap();
        let mut pos = u.nav.position;
        for _ in 0..250 {
            pos = route.advance(&map, pos, 0.05);
        }
        assert!(pos.distance(goal) < 0.001);
    }
    #[test]
    fn unreachable_investigation_marks_investigated_and_falls_back_to_patrol() {
        let mut map = arena();
        map.patrol = vec![p(2.5, 2.5)];
        // Full dividing wall across the entire map height isolates the remembered position.
        map.obstacles.push(Obstacle {
            x: 7,
            y: 0,
            width: 1,
            height: 12,
            height_metres: 2.5,
        });
        let mut u = unit(p(5.5, 5.5));
        u.perception.remember_for_test(p(9.5, 5.5), 0);
        let d = choose(&u, &map, None);
        assert!(d.mark_investigated);
        assert_eq!(d.behavior, Behavior::Searching);
        assert_eq!(d.goal, Some(p(2.5, 2.5)));
    }
    #[test]
    fn fallback_reaches_solid_protection_and_retains_goal() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 5,
            y: 3,
            width: 1,
            height: 1,
            height_metres: 2.5,
        });
        let enemy = p(12.5, 5.5);
        let mut u = unit(p(8.5, 5.5));
        u.doctrine.fallback_hp = 100.0;
        let d = choose(&u, &map, Some(enemy));
        let goal = d.goal.unwrap();
        assert!(
            map::shot_fraction(&map, enemy, goal) < map::shot_fraction(&map, enemy, u.nav.position)
        );
        let mut route = d.route.unwrap();
        u.nav.fallback_goal = Some(goal);
        u.nav.fallback_threat = Some(enemy);
        for _ in 0..200 {
            u.nav.position = route.advance(&map, u.nav.position, 0.05);
            if u.nav.position.distance(goal) > 0.3 {
                assert_eq!(choose(&u, &map, Some(enemy)).goal, Some(goal));
            }
        }
        assert!(u.nav.position.distance(goal) < 0.001);
    }
    #[test]
    fn hidden_enemy_is_not_used_without_memory() {
        let map = arena();
        let mut u = unit(p(2.5, 2.5));
        u.doctrine.fallback_hp = 100.0;
        let d = choose(&u, &map, None);
        assert_eq!(d.behavior, Behavior::Defending);
        assert!(d.goal.is_none());
    }
    #[test]
    fn position_preferences_choose_distinct_reachable_positions() {
        let mut map = arena();
        map.obstacles.push(Obstacle {
            x: 9,
            y: 4,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
        for y in 5..8 {
            for x in 5..9 {
                map.surfaces[y * 16 + x] = Surface::Woodland;
            }
        }
        let enemy = p(12.5, 5.5);
        let mut u = unit(p(8.5, 6.5));
        u.doctrine.position_preference = PositionPreference::Cover;
        let cover_decision = choose(&u, &map, Some(enemy));
        let cover = cover_decision.goal.unwrap();
        u.doctrine.position_preference = PositionPreference::Concealment;
        let concealed_decision = choose(&u, &map, Some(enemy));
        let concealed = concealed_decision.goal.unwrap();
        assert_ne!(cover, concealed);
        assert!(
            map::shot_fraction(&map, enemy, cover) < map::shot_fraction(&map, enemy, concealed)
        );
        assert!(
            map::spotting_cost(&map, enemy, concealed) > map::spotting_cost(&map, enemy, cover)
        );
        let mut moving = u.clone();
        moving.doctrine.position_preference = PositionPreference::Cover;
        moving.combat.behavior = Behavior::Advancing;
        moving.nav.goal = Some(cover);
        let mut cover_route = cover_decision.route.clone().unwrap();
        for _ in 0..20 {
            moving.nav.position = cover_route.advance(&map, moving.nav.position, 0.05);
            if moving.nav.position.distance(cover) > 0.2 {
                assert_eq!(choose(&moving, &map, Some(enemy)).goal, Some(cover));
            }
        }
        for (goal, mut route) in [
            (cover, cover_decision.route.unwrap()),
            (concealed, concealed_decision.route.unwrap()),
        ] {
            let mut pos = u.nav.position;
            for _ in 0..200 {
                pos = route.advance(&map, pos, 0.05);
            }
            assert!(pos.distance(goal) < 0.001);
        }
    }
    #[test]
    fn empty_ammunition_withdrawal_depends_on_doctrine() {
        let map = arena();
        let mut u = unit(p(5.5, 5.5));
        while u.inventory.consume("rifle-ammo").is_ok() {}
        for w in &mut u.combat.weapons {
            w.loaded = 0;
        }
        let retreat = choose(&u, &map, Some(p(10.5, 5.5)));
        assert_eq!(retreat.behavior, Behavior::FallingBack);
        u.doctrine.out_of_ammo_behavior = OutOfAmmoBehavior::ContinueDoctrine;
        let continued = choose(&u, &map, Some(p(10.5, 5.5)));
        assert_eq!(continued.behavior, Behavior::Engaging);
    }
    #[test]
    fn patrol_follows_faction_patrol_direction() {
        let mut map = arena();
        map.patrol = vec![p(2.5, 2.5), p(6.5, 2.5), p(10.5, 2.5)];
        let mut u = unit(p(6.5, 2.5));
        u.nav.patrol_index = 1;
        let input = DecisionInput {
            unit: &u,
            visible_enemy: None,
            allies: &[],
            tick: 1,
            visible_enemy_revealed: false,
            formation: None,
            order: None,
            mount: None,
        };
        let forward = decide(&input, &map, PatrolDirection::Forward);
        let reverse = decide(&input, &map, PatrolDirection::Reverse);
        assert_eq!(forward.patrol_index, 2);
        assert_eq!(forward.goal, Some(p(10.5, 2.5)));
        assert_eq!(reverse.patrol_index, 0);
        assert_eq!(reverse.goal, Some(p(2.5, 2.5)));
    }
    #[test]
    fn short_range_weapon_caps_approach_and_reposition_distance() {
        let mut map = arena();
        // Cover at (6, 5) sits 6.5 m from enemy at (12.5, 5.5): inside doctrine 10 m, outside carbine 5 m.
        map.obstacles.push(Obstacle {
            x: 6,
            y: 5,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
        let mut u = Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "infantry".into(),
            position: p(8.5, 5.5),
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: Some(UnitLoadout::Inline {
                entries: vec![
                    LoadoutEntry {
                        item_id: "test-carbine".into(),
                        quantity: 1,
                    },
                    LoadoutEntry {
                        item_id: "rifle-ammo".into(),
                        quantity: 30,
                    },
                ],
            }),
            ..Default::default()
        });
        u.doctrine.engagement_distance = 10.0;
        u.doctrine.position_preference = PositionPreference::Cover;
        let enemy = p(12.5, 5.5);
        // Unit is 4.0 m from enemy (within carbine range 5.0 m): reposition must not pick cover > 5.0 m away.
        let decision = choose(&u, &map, Some(enemy));
        if let Some(goal) = decision.goal {
            assert!(
                goal.distance(enemy) <= 5.0 + 1e-9,
                "reposition goal must stay within equipped weapon range (5.0 m), got {}",
                goal.distance(enemy)
            );
        }
        // Unit at 7.0 m from enemy (within doctrine 10.0 m, beyond carbine 5.0 m): must advance to <= 5.0 m.
        u.nav.position = p(5.5, 5.5);
        let approach = choose(&u, &map, Some(enemy));
        assert_eq!(approach.behavior, Behavior::Advancing);
        let approach_goal = approach.goal.expect("must approach to weapon range");
        assert!(
            approach_goal.distance(enemy) <= 5.0 + 1e-6,
            "approach goal must close to weapon range (5.0 m), got {}",
            approach_goal.distance(enemy)
        );
    }
}
