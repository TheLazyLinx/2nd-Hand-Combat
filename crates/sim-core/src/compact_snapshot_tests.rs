//! `write_units` tests. They read literal byte offsets on purpose, so they pin the wire format
//! independently of the `compact_layout.rs` constants.

use super::*;
use crate::Battle;

fn read_f64(buf: &[u8], off: usize) -> f64 {
    f64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}
fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}
fn read_target_id(rec: &[u8]) -> Option<u32> {
    (rec[41] & COMPACT_FLAG_HAS_TARGET != 0).then(|| read_u32(rec, 36))
}

#[test]
fn compact_binary_encoding_matches_full_snapshot_and_tracks_inventory_changes() {
    let mut map = ArenaMap::flat(16, 8);
    map.surfaces[2 * 16 + 3] = Surface::Mud;
    map.surfaces[2 * 16 + 7] = Surface::Woodland;
    let mut doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
    // Keep unit 1 engaging even if hit first so this test observes post-combat inventory changes.
    doctrine.fallback_hp = Some(0.0);
    let scenario = Scenario {
        seed: 7,
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(
            map,
            vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        )
    };
    let mut battle = Battle::new(scenario).unwrap();
    let initial_inv = battle.unit_inventory_if_changed(1, 0).expect("initial inv");
    // Inventory starts at version 1 and loads 8 rifle rounds into the tube magazine at start.
    assert_eq!(initial_inv.0, 9);
    assert!(battle.unit_inventory_if_changed(1, initial_inv.0).is_none());
    assert_eq!(
        battle.unit_inventory_if_changed(2, 0).map(|(v, _)| v),
        Some(initial_inv.0)
    );

    for _ in 0..25 {
        battle.step();
    }
    let full = battle.snapshot();
    let mut bytes = Vec::new();
    battle.write_compact_units(&mut bytes);
    assert_eq!(bytes.len(), full.units.len() * COMPACT_UNIT_BYTES);

    for (i, u) in full.units.iter().enumerate() {
        let rec = &bytes[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
        assert_eq!(read_f64(rec, 0), u.position.x);
        assert_eq!(read_f64(rec, 8), u.position.y);
        assert_eq!(read_f64(rec, 16), u.hp.unwrap());
        assert_eq!(read_u32(rec, 24), u.id);
        assert_eq!(read_u32(rec, 28), u.faction);
        assert_eq!(read_u32(rec, 32), u.shots_fired);
        assert_eq!(read_target_id(rec), u.target_id);
        assert_eq!(rec[40], encode_behavior(&u.behavior));
        assert_eq!(rec[41] & COMPACT_FLAG_SUPPLY_WITHHELD, 0);
        assert_eq!(rec[41] & COMPACT_FLAG_HP_WITHHELD, 0);
        assert_eq!(rec[43], 0, "the reserved byte stays zero");
        assert_eq!(read_u32(rec, 44), battle.tick(), "seen now");

        // The inspector-only fields travel in the inspection, equal to the full snapshot's.
        let inspection = battle
            .unit_inspection_for_viewer(&Viewer::AllSeeing, u.id)
            .expect("all-seeing inspects every unit");
        assert_eq!(inspection.terrain, u.terrain);
        assert_eq!(inspection.sustainment, u.sustainment);
        assert_eq!(inspection.mobility_factor, u.mobility_factor);
        assert_eq!(inspection.contacts, u.contacts);
        assert_eq!(inspection.morale, u.morale);
        assert_eq!(inspection.weapon, u.weapon);
        assert_eq!(inspection.vitals, u.vitals);
    }

    // After firing shots, every firing unit's inventory version must advance from its
    // battle-start version (all units start identically at 9) and match the snapshot.
    let mut shooters = 0;
    for shooter in full.units.iter().filter(|u| u.shots_fired > 0) {
        shooters += 1;
        let updated = battle
            .unit_inventory_if_changed(shooter.id, initial_inv.0)
            .expect("a firing unit's inventory changes");
        assert!(updated.0 > initial_inv.0);
        assert_eq!(Some(updated.1), shooter.inventory);
        assert!(battle
            .unit_inventory_if_changed(shooter.id, updated.0)
            .is_none());
    }
    assert!(shooters > 0, "at least one unit fired during combat");
}

#[test]
fn compact_encoding_covers_extended_behaviors_morale_stance_and_fog_privacy() {
    assert_eq!(encode_behavior(&Behavior::Pinned), 7);
    assert_eq!(encode_behavior(&Behavior::Routing), 8);
    assert_eq!(encode_behavior(&Behavior::Surrendered), 9);
    assert_eq!(encode_behavior(&Behavior::Fled), 10);
    assert_eq!(encode_behavior(&Behavior::Charging), 11);
    assert_eq!(encode_behavior(&Behavior::Melee), 12);
    assert_eq!(encode_behavior(&Behavior::Incapacitated), 13);
    assert_eq!(encode_injury(InjuryState::Healthy), 0);
    assert_eq!(encode_injury(InjuryState::LightlyWounded), 1);
    assert_eq!(encode_injury(InjuryState::Incapacitated), 2);
    assert_eq!(encode_injury(InjuryState::Killed), 3);

    assert_eq!(encode_morale(None, false), 0);
    assert_eq!(encode_morale(Some(MoraleStateKind::Steady), false), 1);
    assert_eq!(encode_morale(Some(MoraleStateKind::Shaken), false), 2);
    assert_eq!(
        encode_morale(Some(MoraleStateKind::Pinned), true),
        3 | COMPACT_MORALE_PRONE
    );
    assert_eq!(encode_morale(Some(MoraleStateKind::Broken), false), 4);
    assert_eq!(encode_morale(Some(MoraleStateKind::Surrendered), false), 5);
    assert_eq!(encode_morale(Some(MoraleStateKind::Wary), false), 6);

    let doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
    let scenario = Scenario {
        seed: 3,
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(
            ArenaMap::flat(16, 8),
            vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "fr-infantry-1914".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "de-infantry-1914".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        )
    };
    let mut battle = Battle::new(scenario).unwrap();
    // Step once so post_observations is populated and faction 0 sees unit 2.
    battle.step();
    // Force unit 1 into Pinned + Prone to exercise both state bits and prone bit.
    {
        let m = battle.units_mut_for_test()[0]
            .morale
            .as_mut()
            .expect("1914 unit has morale");
        m.pinned = true;
        m.stance = Stance::Prone;
    }
    let mut all_bytes = Vec::new();
    battle.write_compact_units(&mut all_bytes);
    assert_eq!(all_bytes[42], 3 | COMPACT_MORALE_PRONE);
    assert_eq!(all_bytes[COMPACT_UNIT_BYTES + 42], 1);

    // Faction 0 viewer sees its own morale/stance/wound byte, but the enemy's is zeroed.
    {
        let w = battle.units_mut_for_test()[0]
            .vitals
            .wounds
            .as_mut()
            .expect("1914 unit has wounds");
        w.injury = InjuryState::LightlyWounded;
        w.bleeding_rate = 0.5;
    }
    let mut viewer_bytes = Vec::new();
    let written = battle
        .write_compact_units_for_viewer(&Viewer::Faction { faction_id: 0 }, &mut viewer_bytes);
    assert_eq!(written, 2);
    let expected_own =
        3 | COMPACT_MORALE_PRONE | (1 << COMPACT_INJURY_SHIFT) | COMPACT_WOUND_BLEEDING;
    assert_eq!(viewer_bytes[42], expected_own);
    assert_eq!(viewer_bytes[COMPACT_UNIT_BYTES + 42], 0);
}

#[test]
fn compact_encoding_sets_crewing_mount_bit_and_hides_it_from_hostiles() {
    let mut doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
    doctrine.mission = Some(Mission::Hold);
    let scenario = Scenario {
        seed: 9,
        emplaced_weapons: vec![EmplacedWeaponPlacement {
            id: 1,
            definition_id: "mg-08".into(),
            position: Point { x: 3.5, y: 2.5 },
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(0),
            ammo_rounds: 0,
            assigned_group: None,
            ranged_in: None,
        }],
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(
            ArenaMap::flat(16, 8),
            vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "de-mg-crew-1914".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "fr-infantry-1914".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        )
    };
    let mut battle = Battle::new(scenario).unwrap();
    battle.step();
    let mut all_bytes = Vec::new();
    battle.write_compact_units(&mut all_bytes);
    assert_ne!(
        all_bytes[42] & COMPACT_CREWING_MOUNT,
        0,
        "omniscient compact byte must mark seated gunner with COMPACT_CREWING_MOUNT"
    );
    let mut own_bytes = Vec::new();
    battle.write_compact_units_for_viewer(&Viewer::Faction { faction_id: 0 }, &mut own_bytes);
    assert_ne!(own_bytes[42] & COMPACT_CREWING_MOUNT, 0);
    let mut hostile_bytes = Vec::new();
    let written = battle
        .write_compact_units_for_viewer(&Viewer::Faction { faction_id: 1 }, &mut hostile_bytes);
    assert_eq!(written, 2);
    // Unit 1 is hostile to viewer faction 1 -> its private morale byte must be zeroed.
    assert_eq!(hostile_bytes[42], 0);
}

#[test]
fn compact_encoding_preserves_full_unsigned_32bit_target_ids() {
    let doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
    for (a_id, b_id) in [(0u32, 0x8000_0002u32), (1u32, u32::MAX)] {
        let scenario = Scenario {
            seed: 5,
            time_limit: Some(60.0),
            ..crate::test_builders::scenario(
                ArenaMap::flat(16, 8),
                vec![
                    UnitPlacement {
                        id: a_id,
                        faction: 0,
                        definition_id: "infantry".into(),
                        position: Point { x: 3.5, y: 2.5 },
                        doctrine: doctrine.clone(),
                        group: None,
                        loadout: None,
                        ..Default::default()
                    },
                    UnitPlacement {
                        id: b_id,
                        faction: 1,
                        definition_id: "infantry".into(),
                        position: Point { x: 7.5, y: 2.5 },
                        doctrine: doctrine.clone(),
                        group: None,
                        loadout: None,
                        ..Default::default()
                    },
                ],
            )
        };
        let mut battle = Battle::new(scenario).unwrap();
        battle.step();
        let full = battle.snapshot();
        let mut bytes = Vec::new();
        battle.write_compact_units(&mut bytes);
        assert_eq!(bytes.len(), 2 * COMPACT_UNIT_BYTES);
        for (i, u) in full.units.iter().enumerate() {
            let rec = &bytes[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
            assert_eq!(read_u32(rec, 24), u.id);
            assert_eq!(read_target_id(rec), u.target_id);
            assert!(
                u.target_id.is_some(),
                "expected live target for unit {}",
                u.id
            );
        }
    }
}

#[test]
fn compact_encoding_marks_a_crouched_or_ducked_body_for_its_own_side_only() {
    use crate::test_builders::{scenario, soldier};
    let mut battle = Battle::new(scenario(
        ArenaMap::flat(16, 8),
        vec![
            soldier(1, 0, "fr-infantry-1914", Point { x: 3.5, y: 2.5 }),
            soldier(2, 1, "de-infantry-1914", Point { x: 7.5, y: 2.5 }),
        ],
    ))
    .unwrap();
    battle.step();
    let flags = |battle: &Battle, faction_id: u32| {
        let mut bytes = Vec::new();
        let written =
            battle.write_compact_units_for_viewer(&Viewer::Faction { faction_id }, &mut bytes);
        assert_eq!(
            written, 2,
            "both soldiers stand in the open in sight of each other"
        );
        bytes[41] & 0b11_0000
    };
    assert_eq!(
        flags(&battle, 0),
        0,
        "an upright soldier is neither crouched nor ducked"
    );

    battle.units_mut_for_test()[0].crouch = 0.3;
    assert_eq!(flags(&battle, 0), 1 << 4, "fitted to cover: crouched");

    battle.units_mut_for_test()[0].combat.duck.ducked = true;
    assert_eq!(
        flags(&battle, 0),
        1 << 5,
        "down behind cover: ducked, not crouched"
    );
    assert_eq!(
        flags(&battle, 1),
        0,
        "the enemy is never told how he holds his body"
    );
}
