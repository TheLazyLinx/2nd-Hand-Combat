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
    box_around(&mut map, 2, 17);
    let mut battle = Battle::new(scenario(
        map,
        9,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            // A boxed-in friend keeps faction 0 in the fight (faction mean -> max-y edge).
            soldier(2, 0, "infantry", pt(2.5, 17.5), None),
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
        units.push(soldier(10 + k as u32, 1, "infantry", pt(20.5, y), None));
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Section".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides::default(),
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
