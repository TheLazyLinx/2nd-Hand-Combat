//! Invariants: no unseen-enemy leak, viewer invariance, compact morale byte.

use super::*;

/// Rifleman under fire from a visible enemy, plus an unseen boxed enemy whose position varies.
fn no_leak_battle(hidden_x: u32) -> Battle {
    let mut map = ArenaMap::flat(40, 20);
    box_around(&mut map, hidden_x, 16);
    Battle::new(scenario(
        map,
        11,
        vec![],
        vec![
            soldier(1, 0, RIFLEMAN, pt(10.5, 10.5), None),
            soldier(2, 1, "test-dummy", pt(17.5, 10.5), None),
            soldier(3, 1, "test-dummy", pt(hidden_x as f64 + 0.5, 16.5), None),
        ],
    ))
    .unwrap()
}

#[test]
fn morale_never_reads_an_unseen_enemy_position() {
    let mut a = no_leak_battle(4);
    let mut b = no_leak_battle(34);
    let mut peak_suppression: f64 = 0.0;
    for _ in 0..(40.0 / STEP) as usize {
        a.step();
        b.step();
        let ma = morale_of(&a, 1).snapshot();
        let mb = morale_of(&b, 1).snapshot();
        assert_eq!(ma, mb, "morale diverged at tick {}", a.tick());
        assert!(!unit_by_id(&a, 1)
            .perception
            .threats_slice()
            .iter()
            .any(|t| t.id == 3));
        peak_suppression = peak_suppression.max(ma.suppression);
        if a.is_finished() {
            break;
        }
    }
    assert!(
        peak_suppression > 10.0,
        "the test exercises live suppression ({peak_suppression})"
    );
}

#[test]
fn viewer_queries_leave_morale_outcomes_bit_identical() {
    let build = || first_break_scenario_for_viewers();
    let mut baseline = Battle::new(build()).unwrap();
    let mut observed = Battle::new(build()).unwrap();
    let viewers = [
        Viewer::AllSeeing,
        Viewer::Faction { faction_id: 0 },
        Viewer::Faction { faction_id: 1 },
        Viewer::Group { group_id: 1 },
    ];
    let mut buf = Vec::new();
    for step in 0..(60.0 / STEP) as usize {
        baseline.step();
        observed.step();
        let v = &viewers[step % viewers.len()];
        let _ = observed.snapshot_for_viewer(v);
        let _ = observed.write_compact_units_for_viewer(v, &mut buf);
        let _ = observed.unit_morale_for_viewer(v, 2);
        let _ = observed.unit_contacts_for_viewer(v, 2);
        assert_eq!(
            baseline.snapshot(),
            observed.snapshot(),
            "tick {}",
            baseline.tick()
        );
        if baseline.is_finished() {
            break;
        }
    }
    assert_eq!(baseline.result(), observed.result());
}

fn first_break_scenario_for_viewers() -> Scenario {
    let mut map = ArenaMap::flat(32, 20);
    map.obstacles.push(wall(15, 4, 1, 4));
    let mut units = vec![];
    for (k, y) in [8.5, 9.5, 10.5].into_iter().enumerate() {
        units.push(soldier(1 + k as u32, 0, RIFLEMAN, pt(8.5, y), Some(1)));
        units.push(soldier(10 + k as u32, 1, "test-dummy", pt(17.5, y), None));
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
    scenario(map, 21, groups, units)
}

#[test]
fn compact_morale_byte_encodes_state_and_prone_bit() {
    use crate::compact_layout::{encode_morale, COMPACT_MORALE_PRONE};
    assert_eq!(encode_morale(None, false), 0);
    assert_eq!(encode_morale(Some(MoraleStateKind::Steady), false), 1);
    assert_eq!(
        encode_morale(Some(MoraleStateKind::Pinned), true),
        3 | COMPACT_MORALE_PRONE
    );
    let mut battle = Battle::new(first_break_scenario_for_viewers()).unwrap();
    battle.step();
    let mut buf = Vec::new();
    battle.write_compact_units(&mut buf);
    let stride = crate::compact_layout::COMPACT_UNIT_BYTES;
    assert_eq!(
        buf.len(),
        stride * battle.unit_count(),
        "one record per unit"
    );
    // Units are sorted by ID: 1..=3 riflemen (morale), 10..=12 legacy infantry (no morale).
    let morale = crate::compact_layout::COMPACT_OFFSET_MORALE;
    assert_eq!(buf[morale], 1, "steady rifleman");
    assert_eq!(
        buf[3 * stride + morale],
        0,
        "legacy infantry has no morale byte"
    );
}

#[test]
fn surrendered_enemy_visibility_in_fog_follows_line_of_sight() {
    let mut map = ArenaMap::flat(32, 20);
    box_around(&mut map, 16, 17);
    // Wall separates observer 10 (at x=24.5) from enemy 1 only when placed behind it;
    // observer 3 (at x=16.5, y=12.5) has direct sight to unit 1 (at x=16.5, y=10.5).
    map.obstacles.push(wall(20, 0, 1, 20));
    let mut battle = Battle::new(scenario(
        map,
        9,
        vec![
            GroupDefinition {
                id: 1,
                name: "Near".into(),
                faction: 1,
                parent: None,
                leader: Some(3),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            },
            GroupDefinition {
                id: 2,
                name: "Blocked".into(),
                faction: 1,
                parent: None,
                leader: Some(10),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            },
        ],
        vec![
            soldier(1, 0, RIFLEMAN, pt(16.5, 10.5), None),
            soldier(2, 0, "infantry", pt(16.5, 17.5), None),
            soldier(3, 1, "infantry", pt(16.5, 12.5), Some(1)),
            soldier(10, 1, "infantry", pt(24.5, 10.5), Some(2)),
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
    let near_snap = battle.snapshot_for_viewer(&Viewer::Group { group_id: 1 });
    assert!(
        near_snap.units.iter().any(|u| u.id == 1),
        "surrendered enemy in clear line of sight must stay visible"
    );
    let blocked_snap = battle.snapshot_for_viewer(&Viewer::Group { group_id: 2 });
    assert!(
        !blocked_snap.units.iter().any(|u| u.id == 1),
        "surrendered enemy behind a wall must stay hidden"
    );
}
