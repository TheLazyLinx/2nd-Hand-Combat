//! Native integration tests for fog-of-war redaction of a visible enemy:
//! a viewer sees its position, HP, and behavior, but not its inventory, sustainment, or mobility,
//! in the JSON snapshot, the compact record, or the inventory query. With the player's "Exact
//! enemy health" option off, its HP is withheld too. Units of the viewer's own faction, sibling
//! groups included, keep everything, and All-seeing shows everything.

mod common;

use sim_core::*;

/// North (faction 0): unit 1 in group 1 and unit 2 in unrelated sibling group 2. South
/// (faction 1): enemy 10, ten metres east of unit 1 in open ground.
fn battle() -> Battle {
    let unit = |id: u32, faction: u32, x: f64, y: f64, group: Option<u32>| UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: Point { x, y },
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        group,
        ..Default::default()
    };
    let group = |id: u32, leader: u32| GroupDefinition {
        id,
        name: format!("Section {id}"),
        faction: 0,
        parent: None,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let scenario = Scenario {
        seed: 7,
        groups: vec![group(1, 1), group(2, 2)],
        time_limit: Some(60.0),
        ..common::builders::scenario(
            ArenaMap::flat(30, 12),
            vec![
                unit(1, 0, 5.5, 5.5, Some(1)),
                unit(2, 0, 5.5, 8.5, Some(2)),
                unit(10, 1, 15.5, 5.5, None),
            ],
        )
    };
    let mut battle = Battle::new(scenario).unwrap();
    // A few steps so unit 1 has observed enemy 10.
    for _ in 0..3 {
        battle.step();
    }
    battle
}

const SECTION_1: Viewer = Viewer::Group { group_id: 1 };

fn record(bytes: &[u8], unit_id: u32) -> &[u8; COMPACT_UNIT_BYTES] {
    let (records, rest) = bytes.as_chunks::<COMPACT_UNIT_BYTES>();
    assert!(rest.is_empty());
    records
        .iter()
        .find(|rec| {
            let id = &rec[COMPACT_OFFSET_ID..COMPACT_OFFSET_ID + 4];
            u32::from_le_bytes(id.try_into().unwrap()) == unit_id
        })
        .unwrap_or_else(|| panic!("unit {unit_id} has a compact record"))
}

fn has_supply(snap: &Snapshot, unit_id: u32) -> (bool, bool, bool) {
    let u = snap
        .units
        .iter()
        .find(|u| u.id == unit_id)
        .unwrap_or_else(|| panic!("unit {unit_id} is in the snapshot"));
    (
        u.inventory.is_some(),
        u.sustainment.is_some(),
        u.mobility_factor.is_some(),
    )
}

#[test]
fn json_snapshot_withholds_a_visible_enemys_supply_but_not_friendly_units() {
    let snap = battle().snapshot_for_viewer(&SECTION_1);
    let enemy = snap
        .units
        .iter()
        .find(|u| u.id == 10)
        .expect("enemy 10 is visible");
    assert!(
        enemy.hp.unwrap() > 0.0,
        "the visible enemy still reports HP"
    );
    assert_eq!(has_supply(&snap, 10), (false, false, false));
    assert_eq!(has_supply(&snap, 1), (true, true, true), "own unit");
    assert_eq!(
        has_supply(&snap, 2),
        (true, true, true),
        "sibling group unit"
    );
}

#[test]
fn compact_record_flags_and_inspection_withholds_a_visible_enemys_supply() {
    let battle = battle();
    let mut bytes = Vec::new();
    battle.write_compact_units_for_viewer(&SECTION_1, &mut bytes);
    let flags = |id: u32| record(&bytes, id)[COMPACT_OFFSET_FLAGS];
    assert_ne!(flags(10) & COMPACT_FLAG_SUPPLY_WITHHELD, 0);
    assert_eq!(flags(2) & COMPACT_FLAG_SUPPLY_WITHHELD, 0);

    let inspect = |id: u32| {
        battle
            .unit_inspection_for_viewer(&SECTION_1, id)
            .expect("the unit is visible")
    };
    let enemy = inspect(10);
    assert_eq!((enemy.sustainment, enemy.mobility_factor), (None, None));
    let sibling = inspect(2);
    assert!(sibling.sustainment.expect("sibling sustainment").nutrition > 0.0);
    assert!(sibling.mobility_factor.is_some());
}

#[test]
fn compact_record_marks_soldiers_whose_own_state_is_withheld() {
    let battle = battle();
    let mut bytes = Vec::new();
    battle.write_compact_units_for_viewer(&SECTION_1, &mut bytes);
    let withheld =
        |id: u32| record(&bytes, id)[COMPACT_OFFSET_FLAGS] & COMPACT_FLAG_STATE_WITHHELD != 0;
    assert!(!withheld(1), "own unit");
    assert!(withheld(2), "sibling group unit");
    assert!(withheld(10), "visible enemy");
}

#[test]
fn a_visible_enemys_inventory_cannot_be_inspected() {
    let battle = battle();
    assert!(battle
        .unit_inventory_if_changed_for_viewer(&SECTION_1, 10, 0)
        .is_none());
    assert!(
        battle
            .unit_inventory_if_changed_for_viewer(&SECTION_1, 2, 0)
            .is_some(),
        "sibling group inventory stays inspectable"
    );
}

#[test]
fn all_seeing_viewer_still_shows_enemy_supply() {
    let battle = battle();
    assert_eq!(has_supply(&battle.snapshot(), 10), (true, true, true));
    let mut bytes = Vec::new();
    battle.write_compact_units(&mut bytes);
    assert_eq!(
        record(&bytes, 10)[COMPACT_OFFSET_FLAGS] & COMPACT_FLAG_SUPPLY_WITHHELD,
        0
    );
    assert!(battle.unit_inventory_if_changed(10, 0).is_some());
}

fn hp_withheld(bytes: &[u8], unit_id: u32) -> bool {
    let rec = record(bytes, unit_id);
    let withheld = rec[COMPACT_OFFSET_FLAGS] & COMPACT_FLAG_HP_WITHHELD != 0;
    if withheld {
        assert!(rec[COMPACT_OFFSET_HP..COMPACT_OFFSET_HP + 8]
            .iter()
            .all(|&b| b == 0));
    }
    withheld
}

#[test]
fn exact_enemy_health_off_withholds_only_a_visible_enemys_hp() {
    let battle = battle();
    let frame = battle.viewer_frame(&SECTION_1).with_exact_enemy_hp(false);
    let snap = frame.snapshot();
    let hp = |id: u32| snap.units.iter().find(|u| u.id == id).unwrap().hp;
    assert_eq!(hp(10), None);
    assert!(hp(1).is_some(), "own unit");
    assert!(hp(2).is_some(), "sibling group unit");

    let mut bytes = Vec::new();
    frame.write_compact_units(&mut bytes);
    assert!(hp_withheld(&bytes, 10));
    assert!(!hp_withheld(&bytes, 1));
    assert!(!hp_withheld(&bytes, 2));
}

#[test]
fn exact_enemy_health_is_on_by_default() {
    let battle = battle();
    let frame = battle.viewer_frame(&SECTION_1);
    assert!(frame.snapshot().units.iter().all(|u| u.hp.is_some()));
    let mut bytes = Vec::new();
    frame.write_compact_units(&mut bytes);
    assert!(!hp_withheld(&bytes, 10));
}

#[test]
fn all_seeing_ignores_exact_enemy_health_off() {
    let battle = battle();
    let frame = battle
        .viewer_frame(&Viewer::AllSeeing)
        .with_exact_enemy_hp(false);
    assert!(frame.snapshot().units.iter().all(|u| u.hp.is_some()));
    let mut bytes = Vec::new();
    frame.write_compact_units(&mut bytes);
    assert!(!hp_withheld(&bytes, 10));
}
