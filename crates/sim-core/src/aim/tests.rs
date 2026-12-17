//! Native unit and behavioral tests for ground/beaten-zone fire, zero-leak suspected-contact
//! fire, friendly-fire reticence, overhead clearance, and muzzle obstruction (ADR 0019).

use super::{safety::*, *};
use crate::{catalog, combat, map, perception, terrain::TerrainCache, world::WorldView};

fn infantry(id: u32, faction: u32, pos: Point) -> Unit {
    let mut u = Unit::new(UnitPlacement {
        id,
        faction,
        definition_id: "test-instant-infantry".into(),
        position: pos,
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    u.combat.behavior = Behavior::Defending;
    u
}

/// Flat 320×20 map with a 3 m Woodland hedgerow at `x = 299..302`: open ground to 299 m plus
/// 3 m of Woodland gives spotting cost `304 > 300 m` (hiding units at `x = 303.5`), while
/// ~73% of rifle rounds pass physically through the hedgerow.
fn hedgerow_map() -> ArenaMap {
    let mut map = ArenaMap::flat(320, 20);
    for y in 0..20usize {
        for x in 299..302usize {
            map.surfaces[y * 320 + x] = Surface::Woodland;
        }
    }
    map
}

fn view<'a>(units: &'a [Unit], spatial: &'a SpatialGrid, terrain: Terrain<'a>) -> WorldView<'a> {
    WorldView {
        units,
        spatial,
        terrain,
        tick: 0,
    }
}
#[test]
fn beaten_zone_fire_through_hedgerow_suppresses_unseen_enemy_without_perception_leak() {
    let map = hedgerow_map();
    let shooter_pos = Point { x: 5.5, y: 10.5 };
    let enemy_pos = Point { x: 303.5, y: 10.5 };
    let mut shooter = infantry(1, 0, shooter_pos);
    shooter.combat.beaten_zone_order = Some((enemy_pos, 1.5));
    let mut enemy = infantry(2, 1, enemy_pos);
    enemy.combat.set_attack_cooldown(10_000);
    let mut units = vec![shooter, enemy];

    // Confirm enemy behind the hedgerow is unseen before firing.
    assert!(perception::observe_all(&units, &map, 0, 1).is_empty());

    let mut rng = 42_u64;
    let mut impacts = Vec::new();
    let mut total_suppression = 0.0_f64;
    for shot in 0..6u32 {
        units[0].combat.action_cooldown = 0;
        for w in &mut units[0].combat.weapons {
            w.cooldown = 0;
        }
        combat::execute_recording(&mut units, &map, &mut rng, shot + 1, &mut impacts);
        if let Some(m) = units[1].morale.as_ref() {
            total_suppression += m.pending_suppression;
        }
        // Reset enemy HP if a round struck directly so subsequent rounds continue testing.
        units[1].vitals.hp = units[1].vitals.max_hp;
    }

    assert_eq!(
        units[0].combat.shots, 6,
        "shooter should fire all 6 beaten-zone rounds"
    );
    assert!(
        total_suppression > 0.0,
        "rounds passing through hedgerow should physically suppress unseen enemy"
    );
    assert!(
        units[0].perception.threats().is_empty(),
        "beaten-zone fire must never add unseen enemies to shooter perception memory"
    );
}

#[test]
fn suspected_contact_no_leak_when_unseen_enemy_teleports() {
    let map = hedgerow_map();
    let shooter_pos = Point { x: 5.5, y: 10.5 };
    let remembered = Point { x: 303.5, y: 10.5 };

    let make_units = |enemy_pos: Point| {
        let mut shooter = infantry(1, 0, shooter_pos);
        shooter.doctrine.fire_at_suspected = true;
        shooter.doctrine.engagement_distance = 350.0;
        shooter.perception.remember_for_test(remembered, 10);
        let mut enemy = infantry(2, 1, enemy_pos);
        enemy.combat.set_attack_cooldown(10_000);
        vec![shooter, enemy]
    };

    // Place the unseen, non-firing enemy at two completely different positions behind the hedgerow.
    let mut world_a = make_units(Point { x: 303.5, y: 18.5 });
    let mut world_b = make_units(Point { x: 315.5, y: 2.5 });
    assert!(perception::observe_all(&world_a, &map, 0, 20).is_empty());
    assert!(perception::observe_all(&world_b, &map, 0, 20).is_empty());

    // 1. Target selection returns bit-identical beaten zone regardless of unseen enemy location.
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let mut spatial_a = SpatialGrid::new(map.width, map.height);
    spatial_a.rebuild(&world_a);
    let mut spatial_b = SpatialGrid::new(map.width, map.height);
    spatial_b.rebuild(&world_b);
    let weapon =
        crate::definitions::weapon_spec(world_a[0].inventory.held_weapon_entry().unwrap().1);
    let target_a = select_fire(
        &AimContext {
            unit_idx: 0,
            unit: &world_a[0],
            units: &world_a,
            spatial: &spatial_a,
            terrain,
            tick: 20,
            observed: &[],
        },
        weapon,
        1.0,
        true,
        false,
    );
    let target_b = select_fire(
        &AimContext {
            unit_idx: 0,
            unit: &world_b[0],
            units: &world_b,
            spatial: &spatial_b,
            terrain,
            tick: 20,
            observed: &[],
        },
        weapon,
        1.0,
        true,
        false,
    );
    match (target_a, target_b) {
        (
            Some(AimTarget::BeatenZone {
                center: ca,
                radius: ra,
                source: sa,
            }),
            Some(AimTarget::BeatenZone {
                center: cb,
                radius: rb,
                source: sb,
            }),
        ) => {
            assert_eq!(ca, cb);
            assert_eq!(ra, rb);
            assert_eq!(sa, BeatenZoneSource::SuspectedContact);
            assert_eq!(sb, BeatenZoneSource::SuspectedContact);
        }
        other => panic!("expected identical SuspectedContact beaten zones, got {other:?}"),
    }

    // 2. Full combat execution produces bit-identical RNG state and impact events.
    let mut rng_a = 99_u64;
    let mut rng_b = 99_u64;
    let mut impacts_a = Vec::new();
    let mut impacts_b = Vec::new();
    combat::execute_recording(&mut world_a, &map, &mut rng_a, 20, &mut impacts_a);
    combat::execute_recording(&mut world_b, &map, &mut rng_b, 20, &mut impacts_b);
    assert_eq!(world_a[0].combat.shots, 1);
    assert_eq!(world_b[0].combat.shots, 1);
    assert_eq!(rng_a, rng_b, "RNG draws must be bit-identical");
    assert_eq!(
        impacts_a, impacts_b,
        "shot impact events must be bit-identical"
    );
}

#[test]
fn friendly_fire_reticence_withholds_for_zone_voice_and_corridor_and_resumes_when_clear() {
    let mut map = ArenaMap::flat(80, 24);
    let shooter_pos = Point { x: 5.5, y: 12.5 };
    let zone_center = Point { x: 60.5, y: 12.5 };

    // Case 1: Seen friendly inside beaten zone + 5 m safety margin (outside 30 m voice range).
    let mut shooter = infantry(1, 0, shooter_pos);
    shooter.combat.beaten_zone_order = Some((zone_center, 2.0));
    let ally = infantry(2, 0, Point { x: 64.5, y: 12.5 }); // 4 m from center <= 2 + 5 m
    let mut units = vec![shooter, ally];
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    assert_eq!(
        assess_friendly_safety(
            &units[0],
            0,
            view(&units, &spatial, terrain),
            zone_center,
            2.0,
            0.003
        ),
        FriendlySafety::FriendlyInZone
    );
    assert_eq!(
        evaluate_fire_compliance(
            &units[0],
            AimTarget::BeatenZone {
                center: zone_center,
                radius: 2.0,
                source: BeatenZoneSource::Order,
            },
            true,
            FriendlySafety::FriendlyInZone,
        ),
        FireCompliance::Withhold(WithholdReason::FriendlyInZone)
    );
    let mut rng = 7_u64;
    combat::execute(&mut units, &map, &mut rng, 1);
    assert_eq!(
        units[0].combat.shots, 0,
        "must withhold when seen ally is in beaten zone"
    );

    // Case 2: Seen friendly in firing corridor (halfway, 1.0 m off axis < 2.5 m).
    units[1].nav.position = Point { x: 35.5, y: 13.5 };
    spatial.rebuild(&units);
    assert_eq!(
        assess_friendly_safety(
            &units[0],
            0,
            view(&units, &spatial, terrain),
            zone_center,
            2.0,
            0.003
        ),
        FriendlySafety::FriendlyInCorridor
    );
    combat::execute(&mut units, &map, &mut rng, 2);
    assert_eq!(
        units[0].combat.shots, 0,
        "must withhold when seen ally is in firing corridor"
    );

    // Case 3: Move friendly laterally clear of corridor -> resumes fire immediately.
    units[1].nav.position = Point { x: 35.5, y: 16.5 }; // perp = 4.0 m > max(2.5, 30 * 3 * 0.003)
    spatial.rebuild(&units);
    assert_eq!(
        assess_friendly_safety(
            &units[0],
            0,
            view(&units, &spatial, terrain),
            zone_center,
            2.0,
            0.003
        ),
        FriendlySafety::Clear
    );
    combat::execute(&mut units, &map, &mut rng, 3);
    assert_eq!(
        units[0].combat.shots, 1,
        "must resume fire once ally clears corridor"
    );

    // Case 4: Unseen friendly behind a solid wall but within voice range (<= 30 m) still withholds.
    map.obstacles.push(Obstacle {
        x: 15,
        y: 0,
        width: 1,
        height: 24,
        height_metres: 3.0,
    });
    let wall_cache = TerrainCache::without_neighbors(&map);
    let wall_terrain = wall_cache.view(&map);
    let mut voice_shooter = infantry(1, 0, shooter_pos);
    let close_zone = Point { x: 22.5, y: 12.5 };
    voice_shooter.combat.beaten_zone_order = Some((close_zone, 2.0));
    let voice_ally = infantry(2, 0, Point { x: 20.5, y: 12.5 }); // 15 m away <= 30 m voice range
    let mut voice_units = vec![voice_shooter, voice_ally];
    assert!(
        !map::detectable_t(
            wall_terrain,
            voice_units[0].nav.position,
            voice_units[1].nav.position,
            voice_units[0].body(),
            voice_units[0].spotting_range(),
            voice_units[1].body(),
            false
        ),
        "wall should hide ally visually"
    );
    assert!(
        is_known_friendly(wall_terrain, &voice_units[0], &voice_units[1]),
        "voice-range ally must still count as known"
    );
    combat::execute(&mut voice_units, &map, &mut rng, 4);
    assert_eq!(
        voice_units[0].combat.shots, 0,
        "voice-range ally in zone must withhold fire"
    );
}

#[test]
fn fog_of_war_unseen_out_of_voice_ally_does_not_block_and_can_be_hit() {
    let map = hedgerow_map();
    let shooter_pos = Point { x: 5.5, y: 10.5 };
    let ally_pos = Point { x: 303.5, y: 10.5 }; // 298 m > 30 m voice range, hidden by hedgerow

    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let mut shooter = infantry(1, 0, shooter_pos);
    shooter.combat.beaten_zone_order = Some((ally_pos, MIN_BEATEN_RADIUS_M));
    let hidden_ally = infantry(2, 0, ally_pos);
    assert!(
        !is_known_friendly(terrain, &shooter, &hidden_ally),
        "ally behind hedgerow beyond voice range must be unknown under fog of war"
    );

    let mut blue_on_blue_hits = 0usize;
    for seed in 1..=80u64 {
        let mut units = vec![shooter.clone(), hidden_ally.clone()];
        let mut rng = seed;
        let mut impacts = Vec::new();
        combat::execute_recording(&mut units, &map, &mut rng, 1, &mut impacts);
        assert_eq!(
            units[0].combat.shots, 1,
            "unknown ally must not block beaten-zone fire"
        );
        if impacts
            .iter()
            .any(|ev| ev.friendly_fire && ev.hit_unit_id == Some(2))
        {
            blue_on_blue_hits += 1;
        }
    }
    assert!(
        blue_on_blue_hits > 0,
        "expected natural fog-of-war blue-on-blue hits across 80 seeds, got 0"
    );

    // Moving the same ally just in front of the hedgerow makes it visible and halts fire.
    let visible_ally = infantry(2, 0, Point { x: 298.5, y: 10.5 }); // 5 m from center <= 0.5 + 5 m
    assert!(is_known_friendly(terrain, &shooter, &visible_ally));
    let mut visible_units = vec![shooter, visible_ally];
    let mut rng = 1_u64;
    combat::execute(&mut visible_units, &map, &mut rng, 1);
    assert_eq!(
        visible_units[0].combat.shots, 0,
        "visible ally in zone margin must halt fire"
    );
}

#[test]
fn elevated_fire_base_fires_over_known_ally_in_sunken_lane_when_overhead_clearance_exceeds_margin()
{
    let build_ridge_map = |valley_elev: f64| {
        let mut map = ArenaMap::flat(80, 20);
        let vw = (map.width + 1) as usize;
        for vy in 0..=(map.height as usize) {
            for vx in 0..=(map.width as usize) {
                let elev = if (30..=50).contains(&vx) {
                    valley_elev
                } else {
                    8.0
                };
                map.elevations[vy * vw + vx] = elev;
            }
        }
        map
    };

    // Deep sunken lane (2 m vs 8 m ridges): nominal ray at x=40.5 is ~9.05 m; ally top is 3.75 m.
    // Clearance = 5.30 m > FRIENDLY_OVERHEAD_CLEARANCE_M (1.5 m) -> safe overhead fire!
    let deep_map = build_ridge_map(2.0);
    let shooter_pos = Point { x: 10.5, y: 10.5 };
    let zone_center = Point { x: 65.5, y: 10.5 };
    let ally_pos = Point { x: 40.5, y: 10.5 };
    let mut shooter = infantry(1, 0, shooter_pos);
    shooter.combat.beaten_zone_order = Some((zone_center, 2.0));
    let ally = infantry(2, 0, ally_pos);
    let mut deep_units = vec![shooter.clone(), ally.clone()];

    let deep_cache = TerrainCache::without_neighbors(&deep_map);
    let deep_terrain = deep_cache.view(&deep_map);
    let mut spatial = SpatialGrid::new(deep_map.width, deep_map.height);
    spatial.rebuild(&deep_units);
    assert!(is_known_friendly(
        deep_terrain,
        &deep_units[0],
        &deep_units[1]
    ));
    assert_eq!(
        assess_friendly_safety(
            &deep_units[0],
            0,
            view(&deep_units, &spatial, deep_terrain),
            zone_center,
            2.0,
            0.003
        ),
        FriendlySafety::Clear
    );
    let mut rng = 11_u64;
    combat::execute(&mut deep_units, &deep_map, &mut rng, 1);
    assert_eq!(
        deep_units[0].combat.shots, 1,
        "elevated base should fire safely over sunken lane"
    );

    // Shallow dip (6.5 m vs 8 m ridges): ally top is 8.25 m, 8.25 + 1.5 = 9.75 m >= 9.05 m -> withhold!
    let shallow_map = build_ridge_map(6.5);
    let shallow_cache = TerrainCache::without_neighbors(&shallow_map);
    let shallow_terrain = shallow_cache.view(&shallow_map);
    let mut shallow_units = vec![shooter, ally];
    spatial.rebuild(&shallow_units);
    assert_eq!(
        assess_friendly_safety(
            &shallow_units[0],
            0,
            view(&shallow_units, &spatial, shallow_terrain),
            zone_center,
            2.0,
            0.003
        ),
        FriendlySafety::FriendlyInCorridor
    );
    combat::execute(&mut shallow_units, &shallow_map, &mut rng, 1);
    assert_eq!(
        shallow_units[0].combat.shots, 0,
        "must withhold when overhead clearance is within 1.5 m"
    );
}

#[test]
fn muzzle_obstruction_withholds_behind_tall_wall_but_allows_low_wall_and_distant_wall() {
    let shooter_pos = Point { x: 10.5, y: 10.5 };
    let zone_center = Point { x: 40.5, y: 10.5 };
    let mut shooter = infantry(1, 0, shooter_pos);
    shooter.combat.beaten_zone_order = Some((zone_center, 2.0));

    // 1. Tall 2.4 m wall immediately ahead (0.5 m away, inside MIN_CLEAR_MUZZLE_M = 3.0 m).
    let mut tall_wall_map = ArenaMap::flat(60, 20);
    tall_wall_map.obstacles.push(Obstacle {
        x: 11,
        y: 9,
        width: 1,
        height: 3,
        height_metres: 2.4,
    });
    let tall_cache = TerrainCache::without_neighbors(&tall_wall_map);
    assert!(!muzzle_clear(
        tall_cache.view(&tall_wall_map),
        shooter_pos,
        shooter.body(),
        zone_center
    ));
    let mut units = vec![shooter.clone()];
    let mut rng = 5_u64;
    combat::execute(&mut units, &tall_wall_map, &mut rng, 1);
    assert_eq!(
        units[0].combat.shots, 0,
        "must withhold when hugging a tall wall"
    );

    // 2. Low 0.9 m wall immediately ahead (below 1.4 m standing muzzle height) clears muzzle.
    let mut low_wall_map = ArenaMap::flat(60, 20);
    low_wall_map.obstacles.push(Obstacle {
        x: 11,
        y: 9,
        width: 1,
        height: 3,
        height_metres: 0.9,
    });
    let low_cache = TerrainCache::without_neighbors(&low_wall_map);
    assert!(muzzle_clear(
        low_cache.view(&low_wall_map),
        shooter_pos,
        shooter.body(),
        zone_center
    ));
    let mut low_units = vec![shooter.clone()];
    combat::execute(&mut low_units, &low_wall_map, &mut rng, 1);
    assert_eq!(
        low_units[0].combat.shots, 1,
        "standing soldier should shoot over low wall"
    );

    // 3. Distant 2.4 m wall (14.5 m away, beyond MIN_CLEAR_MUZZLE_M) is allowed to intercept in trace_shot.
    let mut distant_wall_map = ArenaMap::flat(60, 20);
    distant_wall_map.obstacles.push(Obstacle {
        x: 25,
        y: 5,
        width: 1,
        height: 11,
        height_metres: 2.4,
    });
    let mut distant_units = vec![shooter];
    let mut impacts = Vec::new();
    combat::execute_recording(
        &mut distant_units,
        &distant_wall_map,
        &mut rng,
        1,
        &mut impacts,
    );
    assert_eq!(distant_units[0].combat.shots, 1);
    assert_eq!(impacts[0].kind, ImpactKind::Obstacle);
}

#[test]
fn suspected_contact_doctrine_respects_toggle_recency_ammo_reserve_cadence_and_determinism() {
    let map = hedgerow_map();
    let shooter_pos = Point { x: 5.5, y: 10.5 };
    let remembered = Point { x: 303.5, y: 10.5 };

    // 1. Default `fire_at_suspected == false` never shoots without direct sight.
    let mut off_unit = infantry(1, 0, shooter_pos);
    off_unit.doctrine.engagement_distance = 350.0;
    off_unit.perception.remember_for_test(remembered, 10);
    let mut off_units = vec![off_unit];
    combat::execute(&mut off_units, &map, &mut 17, 20);
    assert_eq!(off_units[0].combat.shots, 0);

    // 2. Enabled `fire_at_suspected == true` fires, uses 1.5x cooldown, and is deterministic.
    let run_once = |tick: u32, extra_rounds_to_consume: u32| {
        let mut u = infantry(1, 0, shooter_pos);
        u.doctrine.fire_at_suspected = true;
        u.doctrine.engagement_distance = 350.0;
        u.perception.remember_for_test(remembered, 10);
        for _ in 0..extra_rounds_to_consume {
            u.inventory.consume("rifle-ammo").unwrap();
        }
        let mut units = vec![u];
        let mut rng = 77_u64;
        let mut impacts = Vec::new();
        combat::execute_recording(&mut units, &map, &mut rng, tick, &mut impacts);
        (units.remove(0), rng, impacts)
    };

    let (fired_a, rng_a, impacts_a) = run_once(20, 0);
    let (fired_b, rng_b, impacts_b) = run_once(20, 0);
    assert_eq!(fired_a.combat.shots, 1);
    assert_eq!(fired_b.combat.shots, 1);
    assert_eq!(rng_a, rng_b);
    assert_eq!(impacts_a, impacts_b);
    // Generic rifle cooldown = 3.5 s, suspected multiplier = 1.5 -> (5.25 / 0.05) as u32 = 105 ticks.
    assert_eq!(fired_a.combat.action_cooldown, 105);

    // 3. Recency cap (STEP = 0.05 s -> 6.0 s = 120 ticks): age 6.0 s (tick 130) fires; 6.05 s (tick 131) pauses.
    let (at_cap, _, _) = run_once(130, 0);
    let (past_cap, _, _) = run_once(131, 0);
    assert_eq!(at_cap.combat.shots, 1);
    assert_eq!(past_cap.combat.shots, 0);

    // 4. Ammo reserve: starts with 60 rounds (8 loaded + 52 carried).
    // Consuming 39 carried -> 21 total (> 20) fires; consuming 40 -> 20 total (<= 20) pauses.
    let (above_reserve, _, _) = run_once(20, 39);
    let (at_reserve, _, _) = run_once(20, 40);
    assert_eq!(above_reserve.combat.shots, 1);
    assert_eq!(at_reserve.combat.shots, 0);

    // 5. Multi-hop reported contact expands beaten-zone radius to match `mem.error_radius`.
    let mut rep_unit = infantry(1, 0, shooter_pos);
    rep_unit.doctrine.fire_at_suspected = true;
    rep_unit.doctrine.engagement_distance = 350.0;
    rep_unit.perception.receive_report(
        20,
        &crate::unit::ContactReport {
            enemy_id: 99,
            enemy_faction: 1,
            position: remembered,
            body: crate::unit::Body::upright(crate::definitions::default_unit_spec()),
            observed_tick: 18,
            hops: 3,
            error_radius: 4.5,
        },
    );
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    let units = vec![rep_unit];
    spatial.rebuild(&units);
    let weapon = crate::definitions::weapon_spec(units[0].inventory.held_weapon_entry().unwrap().1);
    match select_fire(
        &AimContext {
            unit_idx: 0,
            unit: &units[0],
            units: &units,
            spatial: &spatial,
            terrain,
            tick: 20,
            observed: &[],
        },
        weapon,
        1.0,
        true,
        false,
    ) {
        Some(AimTarget::BeatenZone {
            center,
            radius,
            source: BeatenZoneSource::SuspectedContact,
        }) => {
            assert_eq!(center, remembered);
            assert!((radius - 4.5).abs() < 1e-9);
        }
        other => panic!("expected reported-contact beaten zone with radius 4.5, got {other:?}"),
    }
}
