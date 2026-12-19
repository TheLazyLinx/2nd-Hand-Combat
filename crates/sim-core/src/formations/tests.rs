//! Native behavioral tests for 1914 squad formations, leader pacing, formation-over-cover,
//! synchronized volley fire, low-initiative stalls, deployment/wheeling inertia, and presets
//! (ADR 0018).

use super::*;
use crate::{catalog, Battle};

pub(super) fn make_squad_scenario(
    map: ArenaMap,
    seed: u32,
    f0_doctrine: DoctrineOverrides,
    f0_positions: &[(u32, Point)],
    f1_positions: &[(u32, Point)],
    f1_doctrine: DoctrineOverrides,
) -> Scenario {
    let mut units = Vec::new();
    for &(id, position) in f0_positions {
        units.push(UnitPlacement {
            id,
            faction: 0,
            definition_id: "test-instant-infantry".into(),
            position,
            doctrine: DoctrineOverrides::default(),
            group: Some(1),
            loadout: None,
            ..Default::default()
        });
    }
    for &(id, position) in f1_positions {
        units.push(UnitPlacement {
            id,
            faction: 1,
            definition_id: "test-instant-infantry".into(),
            position,
            doctrine: DoctrineOverrides::default(),
            group: Some(2),
            loadout: None,
            ..Default::default()
        });
    }
    let leader0 = f0_positions.first().map(|&(id, _)| id);
    let leader1 = f1_positions.first().map(|&(id, _)| id);
    Scenario {
        seed,
        groups: vec![
            GroupDefinition {
                id: 1,
                name: "Section 1".into(),
                faction: 0,
                parent: None,
                leader: leader0,
                doctrine: f0_doctrine,
                standing_plan: None,
            },
            GroupDefinition {
                id: 2,
                name: "Section 2".into(),
                faction: 1,
                parent: None,
                leader: leader1,
                doctrine: f1_doctrine,
                standing_plan: None,
            },
        ],
        time_limit: Some(120.0),
        ..crate::test_builders::scenario(map, units)
    }
}

fn span_xy(positions: &[Point]) -> (f64, f64) {
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in positions {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (max_x - min_x, max_y - min_y)
}

#[test]
fn line_skirmish_line_and_column_arrange_followers_distinctly_and_column_uses_road_bonus() {
    let mut open_map = ArenaMap::flat(180, 60);
    open_map.patrol = vec![Point { x: 150.5, y: 30.5 }];
    // Tall wall hides the distant enemy so the squad marches cleanly in formation.
    open_map.obstacles.push(Obstacle {
        x: 165,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let mut road_map = open_map.clone();
    for y in 20..40usize {
        for x in 0..180usize {
            road_map.surfaces[y * 180 + x] = Surface::Road;
        }
    }
    let f0 = vec![
        (1, Point { x: 20.5, y: 30.5 }),
        (2, Point { x: 19.5, y: 28.5 }),
        (3, Point { x: 19.5, y: 29.5 }),
        (4, Point { x: 19.5, y: 30.5 }),
        (5, Point { x: 19.5, y: 31.5 }),
        (6, Point { x: 19.5, y: 32.5 }),
    ];
    let f1 = vec![(10, Point { x: 175.5, y: 30.5 })];

    let run_form = |m: &ArenaMap, formation: Formation| {
        let sc = make_squad_scenario(
            m.clone(),
            7,
            DoctrineOverrides {
                formation: Some(formation),
                route_preference: Some(RoutePreference::Fastest),
                ..Default::default()
            },
            &f0,
            &f1,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        for _ in 0..400 {
            battle.step();
        }
        let snap = battle.snapshot();
        let leader = snap.units.iter().find(|u| u.id == 1).unwrap().position;
        let followers: Vec<Point> = snap
            .units
            .iter()
            .filter(|u| u.faction == 0 && u.id != 1)
            .map(|u| u.position)
            .collect();
        (leader, followers)
    };

    let (_, line_followers) = run_form(&open_map, Formation::Line);
    let (_, skirm_followers) = run_form(&open_map, Formation::SkirmishLine);
    let (road_line_leader, _) = run_form(&road_map, Formation::Line);
    let (col_leader, col_followers) = run_form(&road_map, Formation::Column);

    let (line_dx, line_dy) = span_xy(&line_followers);
    let (skirm_dx, skirm_dy) = span_xy(&skirm_followers);
    let (col_dx, col_dy) = span_xy(&col_followers);

    // Line: tight lateral rank (dy ~ 6 m for 5 men at 1.5 m) and narrow depth (dx < 2.5 m).
    assert!(
        line_dx < 2.5,
        "Line should have narrow depth, got {line_dx:.2}"
    );
    assert!(
        skirm_dy > line_dy + 8.0,
        "SkirmishLine should spread wider than Line ({skirm_dy:.2} vs {line_dy:.2})"
    );
    assert!(
        skirm_dx < 3.0,
        "SkirmishLine should stay one rank, got {skirm_dx:.2}"
    );
    // Column: deeper along heading than laterally, trailing behind the leader, and faster on road.
    assert!(
        col_dx > col_dy + 1.0,
        "Column should be longer than wide ({col_dx:.2} x {col_dy:.2})"
    );
    assert!(
        col_followers.iter().all(|p| p.x < col_leader.x),
        "Column followers should trail behind the leader"
    );
    assert!(
        col_leader.x > road_line_leader.x + 1.5,
        "Column road bonus should outpace Line on Road ({:.2} vs {:.2})",
        col_leader.x,
        road_line_leader.x
    );

    // Obstacle projection: nominal slot inside a wall shifts to an adjacent open cell within 3 m.
    let mut obs_map = ArenaMap::flat(30, 30);
    obs_map.obstacles.push(Obstacle {
        x: 15,
        y: 15,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    let cache = crate::terrain::TerrainCache::without_neighbors(&obs_map);
    let projected = slots::project_clear(cache.view(&obs_map), Point { x: 15.5, y: 15.5 });
    assert!(!map::blocked_t(cache.view(&obs_map), projected));
    assert!(projected.distance(Point { x: 15.5, y: 15.5 }) <= 3.0 + 1e-6);

    // Leader pacing slows down when followers lag behind.
    assert_eq!(slots::leader_pace_factor(&mut [1.0, 2.0, 3.0, 3.5]), 1.0);
    assert!(slots::leader_pace_factor(&mut [2.0, 6.0, 9.0, 11.0]) < 0.85);
    assert!((slots::leader_pace_factor(&mut [14.0, 15.0]) - 0.60).abs() < 1e-9);
}

#[test]
fn wide_ten_follower_line_avoids_friendly_fire() {
    let map = ArenaMap::flat(160, 40);
    // Leader + 10 followers arranged along the single-rank Line (ADR 0018 Open Question 2).
    let mut f0 = vec![(1, Point { x: 20.5, y: 20.5 })];
    for k in 0..10u32 {
        let y = 13.75 + (k as f64) * 1.5;
        f0.push((k + 2, Point { x: 23.0, y }));
    }
    let f1 = vec![
        (20, Point { x: 135.5, y: 18.5 }),
        (21, Point { x: 135.5, y: 20.5 }),
        (22, Point { x: 135.5, y: 22.5 }),
    ];

    let mut friendly_hits = 0usize;
    let mut total_shots = 0u32;
    for seed in 1..=8u32 {
        let sc = make_squad_scenario(
            map.clone(),
            seed,
            DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(true),
                mission: Some(Mission::Hold),
                engagement_distance: Some(200.0),
                ..Default::default()
            },
            &f0,
            &f1,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(200.0),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        let mut last_tick = 0u32;
        for _ in 0..120 {
            battle.step();
            for ev in battle.impacts_since(last_tick) {
                if ev.friendly_fire && ev.shooter_id <= 11 {
                    friendly_hits += 1;
                }
            }
            last_tick = battle.tick();
        }
        total_shots += battle
            .snapshot()
            .units
            .iter()
            .filter(|u| u.faction == 0)
            .map(|u| u.shots_fired)
            .sum::<u32>();
    }
    assert!(total_shots >= 20, "two-rank line should fire actively");
    assert_eq!(
        friendly_hits, 0,
        "checkerboard two-rank line should avoid rear-to-front friendly fire"
    );
}

#[test]
fn formation_over_cover_holds_slots_under_fire_while_false_seeks_cover_and_pinned_breaks_out() {
    let mut map = ArenaMap::flat(120, 30);
    // Convenient chest-high cover wall 4.5 m north of the squad's line (y = 7..10 -> south edge 10.0,
    // inside 8 m local cover radius, outside 1.5 m formation-over-cover radius).
    map.obstacles.push(Obstacle {
        x: 24,
        y: 7,
        width: 1,
        height: 3,
        height_metres: 0.9,
    });
    let f0 = vec![
        (1, Point { x: 20.5, y: 15.5 }),
        (2, Point { x: 23.0, y: 14.0 }),
        (3, Point { x: 23.0, y: 15.5 }),
        (4, Point { x: 23.0, y: 17.0 }),
    ];
    let f1 = vec![
        (10, Point { x: 95.5, y: 14.5 }),
        (11, Point { x: 95.5, y: 16.5 }),
    ];

    let run = |over_cover: bool| {
        let sc = make_squad_scenario(
            map.clone(),
            3,
            DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(over_cover),
                position_preference: Some(PositionPreference::Cover),
                fallback_hp: Some(0.0),
                mission: Some(Mission::Hold),
                engagement_distance: Some(150.0),
                ..Default::default()
            },
            &f0,
            &f1,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(150.0),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        // Keep shots paused during the opening 60 ticks so we isolate Steady/Shaken
        // formation-over-cover positioning without killing enemies before the Pinned check below.
        for u in battle.units_mut_for_test() {
            u.combat.set_attack_cooldown(1_000);
        }
        for _ in 0..60 {
            battle.step();
        }
        assert!(!battle.is_finished());
        battle
    };

    let hold_battle = run(true);
    let cover_battle = run(false);

    let min_y = |b: &Battle| {
        b.snapshot()
            .units
            .iter()
            .filter(|u| u.faction == 0 && u.id != 1)
            .map(|u| u.position.y)
            .fold(f64::INFINITY, f64::min)
    };
    let hold_min_y = min_y(&hold_battle);
    let cover_min_y = min_y(&cover_battle);
    assert!(
        hold_min_y > 12.5,
        "formation_over_cover=true should hold slots near y~14..17, got min_y={hold_min_y:.2}"
    );
    assert!(
        cover_min_y < hold_min_y - 1.0,
        "formation_over_cover=false should shift north toward wall cover ({cover_min_y:.2} vs {hold_min_y:.2})"
    );

    // A Pinned soldier in a `formation_over_cover=true` squad still drops prone and enters Pinned.
    let mut pinned_battle = hold_battle;
    if let Some(m) = pinned_battle.units_mut_for_test()[1].morale.as_mut() {
        m.add_suppression(90.0);
    }
    for _ in 0..25 {
        pinned_battle.step();
    }
    let u2 = pinned_battle
        .snapshot()
        .units
        .into_iter()
        .find(|u| u.id == 2)
        .unwrap();
    assert_eq!(u2.behavior, Behavior::Pinned);
    assert_eq!(u2.morale.as_ref().unwrap().state, MoraleStateKind::Pinned);
    assert_eq!(u2.morale.as_ref().unwrap().stance, Stance::Prone);
}

#[test]
fn volley_fire_produces_concentrated_bursts_and_higher_peak_suppression_than_at_will() {
    let map = ArenaMap::flat(180, 40);
    // 8-man firing squad vs 2 stationary targets at 130 m.
    let mut f0 = vec![(1, Point { x: 20.5, y: 20.5 })];
    for k in 0..7u32 {
        f0.push((
            k + 2,
            Point {
                x: 23.0,
                y: 15.5 + (k as f64) * 1.5,
            },
        ));
    }
    let f1 = vec![
        (20, Point { x: 150.5, y: 19.5 }),
        (21, Point { x: 150.5, y: 21.5 }),
    ];

    let run = |discipline: FireDiscipline| {
        let mut sc = make_squad_scenario(
            map.clone(),
            19,
            DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(true),
                fire_discipline: Some(discipline),
                mission: Some(Mission::Hold),
                engagement_distance: Some(200.0),
                ..Default::default()
            },
            &f0,
            &f1,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(10.0), // passive targets to measure incoming volley shock cleanly
                ..Default::default()
            },
        );
        for u in &mut sc.units {
            if u.faction == 1 {
                u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
            }
        }
        let mut battle = Battle::new(sc).unwrap();
        // The squad has identified both targets from the opening: the comparison is of fire
        // discipline, not of when each man makes out the targets (`recognition.rs`).
        battle.identify_all_for_test();
        // Desynchronize initial weapon cooldowns so AtWill dribbles shots while Volley holds
        // and releases them together in a concentrated ripple.
        for (idx, u) in battle.units_mut_for_test().iter_mut().enumerate() {
            if u.placement.faction == 0 {
                u.combat.set_attack_cooldown((idx as u32) * 9);
            } else {
                // Keep passive target dummies alive across the full 11 s measurement window
                // so neither discipline terminates early before sustained shot volume compares.
                u.vitals.wounds = None;
                u.vitals.hp = 10_000.0;
                u.vitals.max_hp = 10_000.0;
            }
        }
        let mut shots_per_tick = Vec::new();
        let mut target_supp_history = Vec::new();
        let mut volley_active_ticks = 0usize;
        let mut last_tick = 0u32;
        for _ in 0..220 {
            for u in battle.units_mut_for_test().iter_mut() {
                if u.placement.faction == 1 {
                    if let Some(m) = u.morale.as_mut() {
                        m.morale = 100.0;
                    }
                }
            }
            battle.step();
            let t = battle.tick();
            let count = battle
                .impacts_since(last_tick)
                .into_iter()
                .filter(|ev| ev.shooter_id <= 8)
                .count();
            shots_per_tick.push(count);
            last_tick = t;
            let max_s = battle
                .units_for_test()
                .iter()
                .filter(|u| u.placement.faction == 1)
                .filter_map(|u| u.morale.as_ref().map(|m| m.suppression))
                .fold(0.0_f64, f64::max);
            target_supp_history.push(max_s);
            if battle
                .group_snapshots_for_viewer(&Viewer::AllSeeing)
                .iter()
                .any(|g| g.group_id == 1 && g.volley_active)
            {
                volley_active_ticks += 1;
            }
        }
        // Largest number of F0 shots landing within any 8-tick (0.40 s) window.
        let max_burst: usize = shots_per_tick
            .windows(8)
            .map(|w| w.iter().sum())
            .max()
            .unwrap_or(0);
        // Sharpest 1-second (20-tick) suppression jump driven onto the target.
        let max_1s_supp_jump: f64 = target_supp_history
            .windows(21)
            .map(|w| (w[20] - w[0]).max(0.0))
            .fold(0.0_f64, f64::max);
        let total_shots: usize = shots_per_tick.iter().sum();
        (
            max_burst,
            total_shots,
            max_1s_supp_jump,
            volley_active_ticks,
        )
    };

    let (v_burst, v_total, v_jump, v_active) = run(FireDiscipline::Volley);
    let (a_burst, a_total, a_jump, a_active) = run(FireDiscipline::AtWill);

    assert!(
        v_active > 0,
        "Volley group snapshot should report active volley windows"
    );
    assert_eq!(
        a_active, 0,
        "AtWill must never report active volley windows"
    );
    assert!(
        v_burst >= 5 && v_burst > a_burst,
        "Volley should produce a tighter multi-shooter burst than staggered AtWill ({v_burst} vs {a_burst})"
    );
    assert!(
        v_jump > a_jump,
        "Volley burst should drive a sharper 1 s suppression spike than staggered AtWill ({v_jump:.1} vs {a_jump:.1})"
    );
    assert!(
        v_total <= a_total,
        "Volley should not exceed AtWill sustained shot volume ({v_total} vs {a_total})"
    );
}

#[test]
fn low_initiative_stalls_without_leader_or_during_succession_while_high_initiative_advances() {
    let mut map = ArenaMap::flat(140, 40);
    map.patrol = vec![Point { x: 120.5, y: 20.5 }];
    // Hide the distant enemy behind a wall so patrol advance is measured cleanly without combat stops.
    map.obstacles.push(Obstacle {
        x: 130,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });

    // Case A: Leader placed 45 m behind followers (> 30 m voice range) -> Low stalls, High advances.
    let f0_split = vec![
        (1, Point { x: 5.5, y: 20.5 }),  // leader far behind
        (2, Point { x: 50.5, y: 19.5 }), // 45 m away (> 30 m voice range)
        (3, Point { x: 50.5, y: 21.5 }),
    ];
    let f1_far = vec![(10, Point { x: 135.5, y: 20.5 })];

    let run_split = |init: Initiative| {
        let sc = make_squad_scenario(
            map.clone(),
            5,
            DoctrineOverrides {
                initiative: Some(init),
                ..Default::default()
            },
            &f0_split,
            &f1_far,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        // Hold the distant leader stationary so followers remain outside voice range.
        battle.units_mut_for_test()[0].doctrine.mission = Mission::Hold;
        for _ in 0..80 {
            battle.step();
        }
        battle
            .snapshot()
            .units
            .into_iter()
            .find(|u| u.id == 2)
            .unwrap()
            .position
            .x
    };
    let low_x = run_split(Initiative::Low);
    let high_x = run_split(Initiative::High);
    assert!(
        (low_x - 50.5).abs() < 0.1,
        "out-of-voice Low-initiative follower should stall in place, moved to {low_x:.2}"
    );
    assert!(
        high_x > 53.0,
        "High-initiative follower should advance autonomously, got {high_x:.2}"
    );

    // Case B: Leader killed mid-advance -> Low-initiative squad stalls for 4.0 s (80 ticks),
    // then resumes under its newly promoted acting leader.
    let f0_together = vec![
        (1, Point { x: 20.5, y: 20.5 }),
        (2, Point { x: 22.5, y: 19.5 }),
        (3, Point { x: 22.5, y: 21.5 }),
    ];
    let run_succession = |init: Initiative| {
        let sc = make_squad_scenario(
            map.clone(),
            5,
            DoctrineOverrides {
                initiative: Some(init),
                ..Default::default()
            },
            &f0_together,
            &f1_far,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        for _ in 0..25 {
            battle.step();
        }
        // Kill the designated leader #1.
        battle.units_mut_for_test()[0].vitals.hp = 0.0;
        battle.units_mut_for_test()[0].combat.behavior = Behavior::Dead;
        let x_at_death = battle.units_for_test()[1].nav.position.x;
        // Run 60 ticks (3.0 s, strictly inside the 4.0 s succession stall).
        for _ in 0..60 {
            battle.step();
        }
        let x_during_stall = battle.units_for_test()[1].nav.position.x;
        // Run another 80 ticks (4.0 s, past succession stall) so the successor resumes advancing.
        for _ in 0..80 {
            battle.step();
        }
        let x_after_stall = battle.units_for_test()[1].nav.position.x;
        (x_during_stall - x_at_death, x_after_stall - x_during_stall)
    };
    let (low_stall_dx, low_resume_dx) = run_succession(Initiative::Low);
    let (high_stall_dx, _) = run_succession(Initiative::High);
    assert!(
        low_stall_dx < 0.5 && high_stall_dx > 2.5,
        "Low-initiative squad should stall after leader casualty ({low_stall_dx:.2} m vs High {high_stall_dx:.2} m)"
    );
    assert!(
        low_resume_dx > 1.5,
        "successor should restore initiative after the 4 s stall ({low_resume_dx:.2} m)"
    );
}

#[test]
fn column_to_line_deployment_incurs_inertia_and_respects_multiplier() {
    let mut map = ArenaMap::flat(180, 50);
    map.patrol = vec![Point { x: 160.5, y: 25.5 }];
    map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let f0 = vec![
        (1, Point { x: 20.5, y: 25.5 }),
        (2, Point { x: 19.0, y: 24.75 }),
        (3, Point { x: 19.0, y: 26.25 }),
        (4, Point { x: 17.2, y: 24.75 }),
        (5, Point { x: 17.2, y: 26.25 }),
    ];
    let f1 = vec![(10, Point { x: 175.5, y: 25.5 })];

    let run = |inertia: f64| {
        let sc = make_squad_scenario(
            map.clone(),
            11,
            DoctrineOverrides {
                formation: Some(Formation::Column),
                deployment_inertia: Some(inertia),
                fire_discipline: Some(FireDiscipline::Volley),
                ..Default::default()
            },
            &f0,
            &f1,
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        for _ in 0..25 {
            battle.step();
        }
        let x_before = battle.units_for_test()[0].nav.position.x;
        assert!(battle.set_group_formation(1, Formation::Line));
        let reorg_right_after = battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .into_iter()
            .find(|g| g.group_id == 1)
            .unwrap()
            .reorganizing;
        // Step 100 ticks (5.0 s — still inside the 12 s Column -> Line shakeout of a 5-man
        // squad when inertia = 1.0, ADR 0031 §3).
        for _ in 0..100 {
            battle.step();
        }
        let reorg_at_5s = battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .into_iter()
            .find(|g| g.group_id == 1)
            .unwrap()
            .reorganizing;
        let dx_5s = battle.units_for_test()[0].nav.position.x - x_before;
        // Step another 150 ticks (total 12.5 s > 12 s) -> reorg finishes.
        for _ in 0..150 {
            battle.step();
        }
        let reorg_at_12_5s = battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .into_iter()
            .find(|g| g.group_id == 1)
            .unwrap()
            .reorganizing;
        (reorg_right_after, reorg_at_5s, reorg_at_12_5s, dx_5s)
    };

    let (r0_std, r5_std, r125_std, dx_std) = run(1.0);
    let (r0_zero, r5_zero, _, dx_zero) = run(0.0);

    assert!(
        r0_std && r5_std && !r125_std,
        "inertia=1.0 should reorganize for 12.0 s"
    );
    assert!(
        !r0_zero && !r5_zero,
        "inertia=0.0 should reorganize instantaneously"
    );
    assert!(
        dx_std < dx_zero * 0.7,
        "reorganizing leader should move noticeably slower than instant deploy ({dx_std:.2} vs {dx_zero:.2})"
    );
}

#[test]
fn viewer_filtering_hides_hostile_group_snapshots_and_presets_validate() {
    let cat = catalog();
    let ids: Vec<&str> = cat.doctrine_presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "1914-close-order",
            "1914-skirmish-line",
            "1914-fire-base",
            "1914-march-column",
            "loose-skirmish",
            "1906-german-drill",
            "1914-french-drill",
        ]
    );
    let map = ArenaMap::flat(80, 40);
    let f0 = vec![
        (1, Point { x: 10.5, y: 20.5 }),
        (2, Point { x: 12.5, y: 20.5 }),
    ];
    let f1 = vec![
        (10, Point { x: 70.5, y: 20.5 }),
        (11, Point { x: 68.5, y: 20.5 }),
    ];
    for preset in &cat.doctrine_presets {
        let sc = make_squad_scenario(
            map.clone(),
            1,
            preset.doctrine.clone(),
            &f0,
            &f1,
            DoctrineOverrides::default(),
        );
        let val = crate::validate_scenario(&sc, true);
        assert!(
            val.valid,
            "preset `{}` failed validation: {:?}",
            preset.id, val.issues
        );
    }

    // Viewer invariance & fog-of-war group-snapshot filtering.
    let sc = make_squad_scenario(
        map,
        4,
        cat.doctrine_presets[0].doctrine.clone(),
        &f0,
        &f1,
        cat.doctrine_presets[1].doctrine.clone(),
    );
    let mut b_all = Battle::new(sc.clone()).unwrap();
    let mut b_fac = Battle::new(sc).unwrap();
    for _ in 0..40 {
        b_all.step();
        b_fac.step();
    }
    let snap_all = b_all.snapshot_for_viewer(&Viewer::AllSeeing);
    let snap_f0 = b_fac.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 });
    assert_eq!(snap_all.groups.len(), 2);
    assert_eq!(snap_f0.groups.len(), 1);
    assert_eq!(snap_f0.groups[0].group_id, 1);
    // Underlying simulation outcome stays bit-identical regardless of viewer queries.
    assert_eq!(b_all.snapshot(), b_fac.snapshot());
}

#[test]
fn volley_supports_beaten_zones_and_leaderless_low_initiative_degrades_self_defense() {
    let mut map = ArenaMap::flat(260, 40);
    // Hedgerow hiding unseen targets behind beaten zone at x = 80.5.
    for y in 0..40usize {
        for x in 75..78usize {
            map.surfaces[y * 260 + x] = Surface::Woodland;
        }
    }
    let f0 = vec![
        (1, Point { x: 20.5, y: 20.5 }),
        (2, Point { x: 23.0, y: 19.0 }),
        (3, Point { x: 23.0, y: 20.5 }),
        (4, Point { x: 23.0, y: 22.0 }),
    ];
    let f1 = vec![(10, Point { x: 220.5, y: 20.5 })]; // 200 m away (> 150 m degraded range)

    // 1. Synchronized volley fires on a designated beaten zone.
    let sc_bz = make_squad_scenario(
        map.clone(),
        13,
        DoctrineOverrides {
            formation: Some(Formation::Line),
            fire_discipline: Some(FireDiscipline::Volley),
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        &f0,
        &f1,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    let mut b_bz = Battle::new(sc_bz).unwrap();
    for u in b_bz.units_mut_for_test() {
        if u.placement.faction == 0 {
            u.combat.beaten_zone_order = Some((Point { x: 80.5, y: 20.5 }, 2.0));
        }
    }
    let mut saw_volley = false;
    // The leader's first fire order comes after his 2.0 s command (ADR 0026 §6).
    for _ in 0..80 {
        b_bz.step();
        if b_bz
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .iter()
            .any(|g| g.group_id == 1 && g.volley_active)
        {
            saw_volley = true;
        }
    }
    let bz_shots: u32 = b_bz
        .snapshot()
        .units
        .iter()
        .filter(|u| u.faction == 0)
        .map(|u| u.shots_fired)
        .sum();
    assert!(
        saw_volley && bz_shots >= 3,
        "volley should fire on beaten zone"
    );

    // 2. Out-of-voice Volley follower under Low initiative caps range at 150 m & uses 1.5x cooldown,
    // while High initiative reverts to AtWill and fires at 200 m.
    let open = ArenaMap::flat(260, 40);
    let f0_split = vec![
        (1, Point { x: 5.5, y: 20.5 }), // leader 45 m behind follower #2 (> 30 m voice range)
        (2, Point { x: 50.5, y: 20.5 }), // 170 m from enemy #10 (> 150 m cap, < 400 m rifle range)
    ];
    let run_range = |init: Initiative, enemy_x: f64| {
        let sc = make_squad_scenario(
            open.clone(),
            13,
            DoctrineOverrides {
                fire_discipline: Some(FireDiscipline::Volley),
                initiative: Some(init),
                mission: Some(Mission::Hold),
                engagement_distance: Some(300.0),
                ..Default::default()
            },
            &f0_split,
            &[(
                10,
                Point {
                    x: enemy_x,
                    y: 20.5,
                },
            )],
            DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(10.0),
                ..Default::default()
            },
        );
        let mut battle = Battle::new(sc).unwrap();
        // The enemy is identified from the opening: the 30-tick window tests the fire permission
        // and its cooldown, not identification at up to 170 m (`recognition.rs`).
        battle.identify_all_for_test();
        battle.units_mut_for_test()[0]
            .combat
            .set_attack_cooldown(1_000);
        battle.units_mut_for_test()[2]
            .combat
            .set_attack_cooldown(1_000);
        for _ in 0..30 {
            battle.step();
        }
        (
            battle.units_for_test()[1].combat.shots,
            battle.units_for_test()[1].combat.action_cooldown,
        )
    };
    let (low_far_shots, _) = run_range(Initiative::Low, 220.5); // 170 m > 150 m
    let (high_far_shots, _) = run_range(Initiative::High, 220.5); // 170 m, reverts to AtWill
    let (low_near_shots, low_cd) = run_range(Initiative::Low, 150.5); // 100 m <= 150 m
    assert_eq!(
        low_far_shots, 0,
        "out-of-voice Low-init volley should cap self-defence at 150 m"
    );
    assert!(
        high_far_shots >= 1,
        "out-of-voice High-init volley should revert to AtWill"
    );
    assert!(
        low_near_shots >= 1,
        "Low-init degraded self-defence should fire within 150 m"
    );
    // 3.5 s * 1.5 = 5.25 s = 105 ticks; after <= 30 ticks elapsed, cooldown remains > 70 ticks.
    assert!(
        low_cd > 70,
        "degraded self-defence should apply 1.5x cooldown, got remaining {low_cd}"
    );
}

#[test]
fn column_auto_deploys_on_direct_contact_and_sharp_wheel_triggers_inertia() {
    // 1. Autonomous Column -> SkirmishLine auto-deploy when enemy is sighted in engagement range.
    let mut map = ArenaMap::flat(160, 40);
    map.patrol = vec![Point { x: 140.5, y: 20.5 }];
    let f0 = vec![
        (1, Point { x: 20.5, y: 20.5 }),
        (2, Point { x: 19.0, y: 19.75 }),
        (3, Point { x: 19.0, y: 21.25 }),
    ];
    let f1 = vec![(10, Point { x: 110.5, y: 20.5 })]; // 90 m <= 100 m default engagement range
    let sc = make_squad_scenario(
        map,
        9,
        DoctrineOverrides {
            formation: Some(Formation::Column),
            deployment_inertia: Some(1.0),
            ..Default::default()
        },
        &f0,
        &f1,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    let mut battle = Battle::new(sc).unwrap();
    // Far perception (> 50 m) samples on a 10-tick staggered cadence, and a man at 90 m takes
    // about a second more to identify (`recognition.rs`).
    for _ in 0..40 {
        battle.step();
    }
    let g1 = battle
        .group_snapshots_for_viewer(&Viewer::AllSeeing)
        .into_iter()
        .find(|g| g.group_id == 1)
        .unwrap();
    assert_eq!(g1.formation, Formation::SkirmishLine);
    assert!(
        g1.reorganizing,
        "auto-deploy Column -> SkirmishLine must incur 5 s inertia"
    );

    // 2. Sharp > 45 degree heading wheel in Line incurs wheeling inertia (3.5 s).
    let mut wheel_map = ArenaMap::flat(100, 100);
    wheel_map.patrol = vec![Point { x: 80.5, y: 50.5 }];
    let f0_w = vec![
        (1, Point { x: 30.5, y: 50.5 }),
        (2, Point { x: 33.0, y: 49.0 }),
        (3, Point { x: 33.0, y: 52.0 }),
    ];
    let sc_w = make_squad_scenario(
        wheel_map,
        9,
        DoctrineOverrides {
            formation: Some(Formation::Line),
            deployment_inertia: Some(1.0),
            ..Default::default()
        },
        &f0_w,
        &[(10, Point { x: 95.5, y: 95.5 })],
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    let mut b_w = Battle::new(sc_w).unwrap();
    // Initialize heading east (+x).
    for _ in 0..5 {
        b_w.step();
    }
    assert!(
        !b_w.group_snapshots_for_viewer(&Viewer::AllSeeing)[0].reorganizing,
        "initial heading setup should not trigger wheeling inertia"
    );
    // Redirect leader north (-y, 90 degree wheel > 45 degrees).
    b_w.units_mut_for_test()[0].nav.goal = Some(Point { x: 30.5, y: 10.5 });
    b_w.step();
    assert!(
        b_w.group_snapshots_for_viewer(&Viewer::AllSeeing)[0].reorganizing,
        "90-degree wheel in Line must trigger wheeling inertia"
    );
}

#[test]
fn project_clear_toward_keeps_wall_blocked_slot_on_leaders_side_and_west_line_does_not_cross() {
    // 1. Nominal slot landing inside a wall projects back toward the leader's side (x > 21),
    // never onto the enemy side (x < 20).
    let mut map = ArenaMap::flat(40, 30);
    map.obstacles.push(Obstacle {
        x: 20,
        y: 5,
        width: 1,
        height: 20,
        height_metres: 1.15,
    });
    let cache = crate::terrain::TerrainCache::without_neighbors(&map);
    let projected = slots::project_clear_toward(
        cache.view(&map),
        Point { x: 20.5, y: 15.0 },
        Point { x: 23.0, y: 15.0 },
    );
    assert!(
        projected.x >= 21.0 && !map::blocked_t(cache.view(&map), projected),
        "slot blocked by wall must project back onto leader side, got {projected:?}"
    );

    // 2. West-facing Line keeps northern/southern followers on their existing flanks (zero crossing).
    let open = ArenaMap::flat(120, 40);
    let f0 = vec![(1, Point { x: 10.5, y: 20.5 })];
    let f1 = vec![
        (10, Point { x: 93.0, y: 20.5 }), // leader behind west-facing rank
        (11, Point { x: 90.5, y: 15.5 }), // north flank
        (12, Point { x: 90.5, y: 18.0 }),
        (13, Point { x: 90.5, y: 20.5 }),
        (14, Point { x: 90.5, y: 23.0 }),
        (15, Point { x: 90.5, y: 25.5 }), // south flank
    ];
    let sc = make_squad_scenario(
        open,
        5,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            engagement_distance: Some(10.0),
            ..Default::default()
        },
        &f0,
        &f1,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            formation: Some(Formation::Line),
            formation_spacing: Some(2.5),
            engagement_distance: Some(200.0),
            ..Default::default()
        },
    );
    let mut battle = Battle::new(sc).unwrap();
    for _ in 0..40 {
        battle.step();
    }
    let snap = battle.snapshot();
    let u11 = snap.units.iter().find(|u| u.id == 11).unwrap();
    let u15 = snap.units.iter().find(|u| u.id == 15).unwrap();
    assert!(
        u11.position.y < 17.5 && u15.position.y > 23.5,
        "west-facing Line followers must not swap flanks (u11.y={:.2}, u15.y={:.2})",
        u11.position.y,
        u15.position.y
    );
}

#[test]
fn pinned_leader_retains_volley_command_and_blind_pinned_teammate_does_not_deadlock_volley() {
    let mut map = ArenaMap::flat(260, 40);
    // Chest-high wall at x = 200 blinds prone/pinned soldiers behind it while standing men fire over.
    map.obstacles.push(Obstacle {
        x: 200,
        y: 10,
        width: 1,
        height: 20,
        height_metres: 1.15,
    });
    // Three targets 181 m away (> 150 m degraded cap): one rifle hit can put a man down
    // (ADR 0031 §1), which must not end the battle before the second volley shot.
    let f0 = vec![
        (1, Point { x: 20.5, y: 20.5 }),
        (2, Point { x: 20.5, y: 16.5 }),
        (3, Point { x: 20.5, y: 24.5 }),
    ];
    let f1 = vec![
        (10, Point { x: 204.0, y: 20.0 }), // leader behind wall
        (11, Point { x: 201.5, y: 16.0 }),
        (12, Point { x: 201.5, y: 18.5 }),
        (13, Point { x: 201.5, y: 21.5 }),
        (14, Point { x: 201.5, y: 24.0 }),
    ];
    let mut sc = make_squad_scenario(
        map,
        11,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            engagement_distance: Some(10.0),
            ..Default::default()
        },
        &f0,
        &f1,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            formation: Some(Formation::Line),
            formation_spacing: Some(2.5),
            fire_discipline: Some(FireDiscipline::Volley),
            initiative: Some(Initiative::Low),
            engagement_distance: Some(300.0),
            ..Default::default()
        },
    );
    // The enemies are unarmed: their fire would cut down a teammate before the leader's first
    // order (ADR 0026 §6), and is not what this test is about.
    for u in &mut sc.units {
        if u.faction == 0 {
            u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
        }
    }
    let mut battle = Battle::new(sc).unwrap();
    // Both sides know each other from the opening, so the 4 s window measures the command and
    // the volley, not identification at 181 m (`recognition.rs`).
    battle.identify_all_for_test();
    // Pin the leader (idx 1) and two followers (idx 2, 3) prone behind the 1.15 m wall.
    for idx in [1usize, 2, 3] {
        let u = &mut battle.units_mut_for_test()[idx];
        let m = u.morale.as_mut().unwrap();
        m.suppression = 95.0;
        m.pinned = true;
        m.stance = Stance::Prone;
        u.def = crate::morale::posture_def(u.standing_def, Stance::Prone);
    }
    // Run 80 ticks (4 s): the Pinned leader's first-target command (2.0 s, slowed by his
    // suppression, ADR 0026 §6) is given, and the 2 standing teammates fire at the 181 m enemy on
    // it without dropping to 150 m DegradedSelfDefense or waiting on their blind Pinned mates.
    for _ in 0..80 {
        battle.step();
    }
    let standing_shots: u32 = battle
        .units_for_test()
        .iter()
        .filter(|u| matches!(u.placement.id, 13 | 14))
        .map(|u| u.combat.shots)
        .sum();
    assert!(
        standing_shots >= 2,
        "standing volley teammates should fire past 150 m without 5 s deadlock, got {standing_shots}"
    );
}
