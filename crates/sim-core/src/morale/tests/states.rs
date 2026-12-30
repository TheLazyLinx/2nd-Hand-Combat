//! Morale states and transitions: pinned, routing, flight, surrender, rout, leadership.

use super::*;

#[test]
fn pinned_unit_goes_prone_stops_advancing_then_recovers_and_moves_on() {
    let mut map = ArenaMap::flat(40, 20);
    map.patrol = vec![pt(36.5, 10.5)];
    // The only enemy is boxed in far away: never seen, never firing.
    box_around(&mut map, 35, 2);
    let mut battle = Battle::new(scenario(
        map,
        3,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(3.5, 10.5), None),
            soldier(2, 1, "infantry", pt(35.5, 2.5), None),
        ],
    ))
    .unwrap();
    for _ in 0..20 {
        battle.step();
    }
    let moving_from = unit_by_id(&battle, 1).nav.position;
    assert!(
        moving_from.x > 3.6,
        "rifleman patrols forward before suppression"
    );

    with_morale(&mut battle, 1, |m| m.pending_suppression = 90.0);
    battle.step();
    assert_eq!(morale_of(&battle, 1).kind(), MoraleStateKind::Pinned);
    assert_eq!(unit_by_id(&battle, 1).combat.behavior, Behavior::Pinned);
    let pinned_at = unit_by_id(&battle, 1).nav.position;
    for _ in 0..(1.2 / STEP) as usize {
        battle.step();
    }
    assert_eq!(
        morale_of(&battle, 1).stance,
        Stance::Prone,
        "pinned soldier goes to ground"
    );
    assert!(
        unit_by_id(&battle, 1).def.eye_height < 0.5,
        "prone body geometry is in use"
    );
    assert!(unit_by_id(&battle, 1).nav.position.distance(pinned_at) < 0.05);

    for _ in 0..(12.0 / STEP) as usize {
        battle.step();
    }
    let m = morale_of(&battle, 1);
    assert_ne!(
        m.kind(),
        MoraleStateKind::Pinned,
        "suppression decays and releases the pin"
    );
    assert_eq!(m.stance, Stance::Standing);
    assert!(
        unit_by_id(&battle, 1).nav.position.x > pinned_at.x + 1.0,
        "recovered soldier resumes advancing"
    );
}

#[test]
fn broken_unit_routes_without_firing_and_flees_at_its_retreat_edge() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 29, 2);
    box_around(&mut map, 2, 17);
    let mut battle = Battle::new(scenario(
        map,
        5,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 12.5), None),
            // A boxed-in friend keeps faction 0 combat-effective (faction mean -> max-y edge).
            soldier(3, 0, "infantry", pt(2.5, 17.5), None),
            soldier(2, 1, "infantry", pt(29.5, 2.5), None),
        ],
    ))
    .unwrap();
    battle.step();
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    battle.step();
    assert_eq!(morale_of(&battle, 1).kind(), MoraleStateKind::Broken);
    assert_eq!(unit_by_id(&battle, 1).combat.behavior, Behavior::Routing);
    let start_y = unit_by_id(&battle, 1).nav.position.y;
    for _ in 0..(20.0 / STEP) as usize {
        battle.step();
    }
    let u = unit_by_id(&battle, 1);
    assert_eq!(u.combat.shots, 0, "broken soldiers do not fire");
    assert!(u.is_fled(), "router leaves at its retreat edge");
    assert!(
        u.nav.position.y > start_y + 5.0,
        "it ran toward the nearest (max-y) edge"
    );
    assert!(
        !battle.is_finished(),
        "the boxed friend keeps the battle going"
    );
    let snap = battle.snapshot();
    assert_eq!(
        snap.units.iter().find(|s| s.id == 1).unwrap().behavior,
        Behavior::Fled
    );
    let result = battle.stop();
    let f0 = &result.factions[0];
    assert_eq!(
        (f0.survivors, f0.casualties, f0.surrendered, f0.fled),
        (1, 0, 0, 1)
    );
}

#[test]
fn cornered_broken_unit_surrenders_and_is_never_targeted() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 16, 17);
    let mut battle = Battle::new(scenario(
        map,
        9,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            // A boxed-in friend keeps faction 0 in the fight (faction mean -> max-y edge).
            soldier(2, 0, "infantry", pt(16.5, 17.5), None),
            // Enemy stands between the rifleman and its max-y retreat edge.
            soldier(3, 1, "infantry", pt(16.5, 12.5), None),
        ],
    ))
    .unwrap();
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    for _ in 0..3 {
        battle.step();
    }
    assert_eq!(
        unit_by_id(&battle, 1).combat.behavior,
        Behavior::Surrendered
    );
    let shots_at_surrender = unit_by_id(&battle, 3).combat.shots;
    let hp_at_surrender = unit_by_id(&battle, 1).vitals.hp;
    for _ in 0..(10.0 / STEP) as usize {
        battle.step();
        assert_ne!(unit_by_id(&battle, 3).perception.target, Some(1));
    }
    assert_eq!(unit_by_id(&battle, 3).combat.shots, shots_at_surrender);
    assert_eq!(unit_by_id(&battle, 1).vitals.hp, hp_at_surrender);
    assert!(
        !battle.is_finished(),
        "boxed friend is still combat-effective"
    );
    let result = battle.stop();
    let f0 = &result.factions[0];
    assert_eq!(
        (f0.survivors, f0.casualties, f0.surrendered, f0.fled),
        (1, 1, 1, 0)
    );
}

#[test]
fn rout_ends_battle_when_last_effective_unit_breaks() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 29, 2);
    let mut battle = Battle::new(scenario(
        map,
        2,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            soldier(3, 1, "infantry", pt(29.5, 2.5), None),
        ],
    ))
    .unwrap();
    battle.step();
    assert!(!battle.is_finished());
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    battle.step();
    let result = battle
        .result()
        .expect("breaking the last effective unit ends the battle");
    assert_eq!(result.reason, ResultReason::Rout);
    assert_eq!(result.winner, Some(1));
    let f0 = &result.factions[0];
    // The broken soldier is alive and on the map: a survivor, not a casualty.
    assert_eq!(
        (f0.survivors, f0.casualties, f0.surrendered, f0.fled),
        (1, 0, 0, 0)
    );
    let f1 = &result.factions[1];
    assert_eq!((f1.survivors, f1.casualties), (1, 0));
}

/// Four riflemen under fire from four legacy infantry behind low walls; the group's designated
/// leader is boxed in (safe, unseeing) either within voice range or far beyond it. Returns the
/// first tick any non-leader member breaks (or `u32::MAX`).
fn first_break_tick(seed: u32, leader_near: bool) -> u32 {
    let mut map = ArenaMap::flat(64, 20);
    let leader_x = if leader_near { 6 } else { 60 };
    box_around(&mut map, leader_x, 10);
    for y in 8..12 {
        map.obstacles.push(Obstacle {
            x: 19,
            y,
            width: 1,
            height: 1,
            height_metres: 0.9,
        });
    }
    let mut units = vec![soldier(
        1,
        0,
        RIFLEMAN,
        pt(leader_x as f64 + 0.5, 10.5),
        Some(1),
    )];
    for (k, y) in [8.5, 9.5, 10.5, 11.5].into_iter().enumerate() {
        units.push(soldier(2 + k as u32, 0, RIFLEMAN, pt(11.5, y), Some(1)));
        units.push(soldier(10 + k as u32, 1, "test-dummy", pt(20.5, y), None));
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Section".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    let mut battle = Battle::new(scenario(map, seed, groups, units)).unwrap();
    while !battle.is_finished() && battle.tick() < (120.0 / STEP) as u32 {
        battle.step();
        if (2..=5).any(|id| unit_by_id(&battle, id).is_broken()) {
            return battle.tick();
        }
    }
    u32::MAX
}

#[test]
fn group_with_its_leader_in_voice_range_breaks_later() {
    let mut later = 0;
    let mut broke_without = 0;
    for seed in 1..=10 {
        let with_leader = first_break_tick(seed, true);
        let without = first_break_tick(seed, false);
        if without != u32::MAX {
            broke_without += 1;
        }
        if with_leader > without {
            later += 1;
        }
    }
    assert!(
        broke_without >= 8,
        "leaderless groups should break under this fire ({broke_without}/10)"
    );
    assert!(
        later >= 8,
        "leader present broke later in only {later}/10 seeds"
    );
}

/// A rifleman at `man`, a boxed-in friend with his box around column `boxed`, and an enemy at
/// `enemy` who sees him at once and takes aim.
fn under_aim(man: Point, boxed: u32, enemy: Point) -> Battle {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, boxed, 17);
    let friend = pt(f64::from(boxed) + 0.5, 17.5);
    let units = vec![
        soldier(1, 0, RIFLEMAN, man, None),
        soldier(2, 0, "infantry", friend, None),
        soldier(3, 1, "infantry", enemy, None),
    ];
    Battle::new(scenario(map, 9, vec![], units)).unwrap()
}

/// Lets the man break so that he is out of the fight `ticks` later, on the very tick on which the
/// enemy would first have fired at him, and checks that he is not shot at.
fn out_of_the_fight_before_the_shot(start: impl Fn() -> Battle, ticks: usize) -> Battle {
    let mut steady = start();
    let mut first_shot = 0;
    while unit_by_id(&steady, 3).combat.shots == 0 {
        steady.step();
        first_shot += 1;
        assert!(first_shot < 200, "the enemy never fires at a steady man");
    }
    let mut battle = start();
    let hp = unit_by_id(&battle, 1).vitals.hp;
    for _ in 0..first_shot - ticks {
        battle.step();
    }
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    for _ in 0..ticks {
        assert!(!unit_by_id(&battle, 1).is_surrendered() && !unit_by_id(&battle, 1).is_fled());
        battle.step();
    }
    assert_eq!(unit_by_id(&battle, 3).combat.shots, 0);
    assert_eq!(unit_by_id(&battle, 1).vitals.hp, hp);
    battle
}

#[test]
fn surrendering_and_fleeing_units_are_not_shot_on_transition_tick() {
    // He breaks and looks for a way out, and a tick later finds the enemy in it.
    let start = || under_aim(pt(16.5, 10.5), 16, pt(16.5, 12.5));
    let battle = out_of_the_fight_before_the_shot(start, 2);
    assert_eq!(
        unit_by_id(&battle, 1).combat.behavior,
        Behavior::Surrendered
    );
    // He stands on his side's edge, the enemy behind him, and leaves the map as he breaks.
    let start = || under_aim(pt(16.5, 19.5), 19, pt(16.5, 17.0));
    let battle = out_of_the_fight_before_the_shot(start, 1);
    assert!(unit_by_id(&battle, 1).is_fled());
}

#[test]
fn pending_stance_change_does_not_complete_after_death_or_surrender() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 29, 2);
    box_around(&mut map, 2, 17);
    let mut battle = Battle::new(scenario(
        map,
        4,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            soldier(2, 0, "infantry", pt(2.5, 17.5), None),
            soldier(3, 1, "infantry", pt(29.5, 2.5), None),
        ],
    ))
    .unwrap();
    // Pin unit 1 so a standing -> prone stance transition is queued.
    with_morale(&mut battle, 1, |m| m.pending_suppression = 90.0);
    battle.step();
    assert!(morale_of(&battle, 1).stance_change.is_some());
    assert_eq!(morale_of(&battle, 1).stance, Stance::Standing);

    // Kill unit 1 before the stance timer finishes; stance must stay standing and timer clear.
    battle.units_mut_for_test()[0].vitals.hp = 0.0;
    for _ in 0..30 {
        battle.step();
    }
    assert_eq!(morale_of(&battle, 1).stance, Stance::Standing);
    assert!(morale_of(&battle, 1).stance_change.is_none());
    assert!(unit_by_id(&battle, 1).def.eye_height > 1.0);
}

#[test]
fn cornered_detects_blocking_enemy_behind_a_closer_frontal_enemy() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 16, 17);
    let mut battle = Battle::new(scenario(
        map,
        7,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            soldier(2, 0, "infantry", pt(16.5, 17.5), None),
            // Closer enemy (2 m) is in front (away from max-y retreat edge).
            soldier(3, 1, "infantry", pt(16.5, 8.5), None),
            // Slightly farther enemy (3 m, still inside surrender_range) blocks the retreat edge.
            soldier(4, 1, "infantry", pt(16.5, 13.5), None),
        ],
    ))
    .unwrap();
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    // He breaks and looks for a way out, then finds it barred.
    battle.step();
    battle.step();
    assert_eq!(
        unit_by_id(&battle, 1).combat.behavior,
        Behavior::Surrendered,
        "a closer frontal enemy must not mask another enemy blocking the retreat edge"
    );
}

#[test]
fn acting_leader_surrendering_still_shocks_group_members() {
    let run = |surrenderer_is_leader: bool| {
        let mut map = ArenaMap::flat(32, 20);
        box_around(&mut map, 19, 17);
        let mut enemy = soldier(3, 1, "infantry", pt(16.5, 12.5), None);
        enemy.loadout = Some(UnitLoadout::Inline {
            entries: vec![LoadoutEntry {
                item_id: "rifle".into(),
                quantity: 1,
            }],
        });
        let groups = vec![GroupDefinition {
            id: 1,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(if surrenderer_is_leader { 1 } else { 2 }),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }];
        let mut battle = Battle::new(scenario(
            map,
            5,
            groups,
            vec![
                soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), Some(1)),
                soldier(2, 0, RIFLEMAN, pt(13.5, 10.5), Some(1)),
                soldier(4, 0, "infantry", pt(19.5, 17.5), None),
                enemy,
            ],
        ))
        .unwrap();
        // Force unit 1 to break on tick 1 and, his way out barred, surrender on tick 2.
        with_morale(&mut battle, 1, |m| m.morale = 5.0);
        battle.step();
        battle.step();
        assert_eq!(
            unit_by_id(&battle, 1).combat.behavior,
            Behavior::Surrendered
        );
        // Tick 3 applies queued casualty shock from tick 2 to unit 2.
        battle.step();
        morale_of(&battle, 2).morale
    };
    let after_leader_surrender = run(true);
    let after_member_surrender = run(false);
    assert!(
        after_leader_surrender < after_member_surrender - 1.0,
        "leader surrender ({after_leader_surrender:.2}) should shock group more than non-leader ({after_member_surrender:.2})"
    );
}

#[test]
fn surrendered_only_faction_does_not_win_by_elimination() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 16, 17);
    let mut battle = Battle::new(scenario(
        map,
        9,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            soldier(2, 0, "infantry", pt(16.5, 17.5), None),
            soldier(3, 1, "infantry", pt(16.5, 12.5), None),
        ],
    ))
    .unwrap();
    with_morale(&mut battle, 1, |m| m.morale = 5.0);
    // He breaks and looks for a way out, then finds it barred.
    battle.step();
    battle.step();
    assert_eq!(
        unit_by_id(&battle, 1).combat.behavior,
        Behavior::Surrendered
    );
    // Both remaining combat-effective units (2 and 3) die; only surrendered unit 1 has hp > 0.
    for u in battle.units_mut_for_test() {
        if u.placement.id == 2 || u.placement.id == 3 {
            u.vitals.hp = 0.0;
        }
    }
    battle.step();
    let result = battle.result().expect("battle ends when no side can act");
    assert_eq!(result.reason, ResultReason::Rout);
    assert_eq!(
        result.winner, None,
        "a side with only surrendered soldiers must not win by elimination"
    );
}
