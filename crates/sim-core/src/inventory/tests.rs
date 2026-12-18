//! Unit tests for `Inventory`: capacity and hand bookkeeping, atomic item use with rollback,
//! load factors, and building an inventory from a loadout.

use super::*;

fn entry(id: u32, item: &str, quantity: u32) -> Entry {
    Entry {
        id,
        item: item_id_by_str(item).expect("known test item"),
        quantity,
    }
}

fn from_parts(
    entries: Vec<Entry>,
    left: Option<u32>,
    right: Option<u32>,
    max_weight: u32,
    max_volume: u32,
) -> Result<Inventory, InventoryError> {
    Inventory::from_entries(entries, left, right, max_weight, max_volume)
}

#[test]
fn default_quick_use_restores_rifle_and_consumes_one() {
    let mut inv = Inventory::default_infantry();
    assert_eq!(
        (inv.snapshot().weight_grams, inv.snapshot().stowed_volume_ml),
        (9340, 6200)
    );
    inv.use_item("water").unwrap();
    let after = inv.snapshot();
    assert_eq!((after.weight_grams, after.stowed_volume_ml), (8840, 5700));
    assert_eq!((after.left_hand, after.right_hand), (Some(1), Some(1)));
    assert_eq!(inv.count("water"), 1);
    assert_eq!(after.uses[0].count, 1);
}

#[test]
fn construction_checks_capacity_boundaries_and_overflow() {
    assert!(from_parts(vec![entry(1, "water", 2)], None, None, 1000, 1000).is_ok());
    assert!(matches!(
        from_parts(vec![entry(1, "water", 2)], None, None, 999, 1000),
        Err(InventoryError::Capacity)
    ));
    assert!(matches!(
        from_parts(vec![entry(1, "water", 2)], None, None, 1000, 999),
        Err(InventoryError::Capacity)
    ));
    assert!(matches!(
        from_parts(
            vec![entry(1, "water", u32::MAX)],
            None,
            None,
            u32::MAX,
            u32::MAX
        ),
        Err(InventoryError::Overflow)
    ));
}

#[test]
fn held_items_require_valid_hand_references_and_single_instances() {
    assert!(from_parts(vec![entry(1, "rifle", 1)], Some(1), Some(1), 4000, 0).is_ok());
    assert!(matches!(
        from_parts(vec![entry(1, "rifle", 1)], Some(1), None, 4000, 6000),
        Err(InventoryError::InvalidHands)
    ));
    assert!(matches!(
        from_parts(vec![entry(1, "water", 2)], Some(1), None, 1000, 1000),
        Err(InventoryError::InvalidHands)
    ));
    assert!(matches!(
        from_parts(vec![entry(1, "water", 1)], Some(1), Some(1), 500, 500),
        Err(InventoryError::InvalidHands)
    ));
    assert!(matches!(
        from_parts(vec![], Some(7), None, 0, 0),
        Err(InventoryError::InvalidHands)
    ));
    assert!(matches!(
        from_parts(vec![entry(1, "water", 0)], Some(1), None, 500, 500),
        Err(InventoryError::InvalidHands)
    ));
}

#[test]
fn equip_splits_stack_with_stable_original_id() {
    let mut inv = from_parts(vec![entry(5, "water", 2)], None, None, 1000, 1000).unwrap();
    let held = inv.equip(5, true).unwrap();
    assert_ne!(held, 5);
    assert_eq!(
        inv.entries,
        vec![entry(5, "water", 1), entry(held, "water", 1)]
    );
    assert_eq!(inv.snapshot().stowed_volume_ml, 500);
}

#[test]
fn intermediate_stow_failure_rolls_back_before_supply_is_removed() {
    let mut inv = from_parts(
        vec![
            entry(1, "rifle", 1),
            entry(2, "water", 2),
            entry(3, "ration", 10),
            entry(4, "frag-grenade", 1),
        ],
        Some(1),
        Some(1),
        20000,
        15000,
    )
    .unwrap();
    assert_eq!(inv.snapshot().stowed_volume_ml, 9400);
    let before = inv.snapshot();
    assert_eq!(inv.use_item("water"), Err(InventoryError::Capacity));
    assert_eq!(inv.snapshot(), before);
}

#[test]
fn unavailable_and_unknown_items_leave_state_unchanged() {
    let mut inv = Inventory::default_infantry();
    let before = inv.snapshot();
    assert_eq!(inv.use_item("unknown"), Err(InventoryError::UnknownItem));
    assert_eq!(inv.consume("unknown"), Err(InventoryError::UnknownItem));
    for _ in 0..60 {
        inv.consume("rifle-ammo").unwrap();
    }
    let empty = inv.snapshot();
    assert_eq!(inv.consume("rifle-ammo"), Err(InventoryError::Unavailable));
    assert_eq!(inv.snapshot(), empty);
    assert_ne!(before, empty);
}

#[test]
fn reusable_tools_and_weapons_cannot_be_consumed() {
    let mut inventory = Inventory::default_infantry();
    let before = inventory.snapshot();
    for id in ["entrenching-tool", "rifle"] {
        assert!(!inventory.can_use(id));
        assert_eq!(inventory.use_item(id), Err(InventoryError::NotConsumable));
        assert_eq!(inventory.consume(id), Err(InventoryError::NotConsumable));
    }
    assert_eq!(inventory.snapshot(), before);
}

#[test]
fn eligibility_matches_transactions_across_inventory_states() {
    let mut scenarios = vec![
        Inventory::default_infantry(),
        from_parts(
            vec![
                entry(1, "rifle", 1),
                entry(2, "water", 2),
                entry(3, "ration", 10),
                entry(4, "frag-grenade", 1),
            ],
            Some(1),
            Some(1),
            20000,
            15000,
        )
        .unwrap(),
        from_parts(vec![entry(1, "water", 1)], Some(1), None, 500, 500).unwrap(),
    ];
    for inv in &mut scenarios {
        for id in [
            "unknown",
            "water",
            "ration",
            "frag-grenade",
            "rifle-ammo",
            "rifle",
        ] {
            assert_eq!(inv.can_use(id), inv.clone().use_item(id).is_ok(), "{id}");
        }
    }
}

#[test]
fn repeated_uses_do_not_accumulate_split_entries() {
    let mut inv = from_parts(vec![entry(1, "water", 100)], None, None, 50000, 50000).unwrap();
    for _ in 0..99 {
        inv.use_item("water").unwrap();
        assert_eq!(inv.entries.len(), 1);
    }
    assert_eq!(inv.entries[0], entry(1, "water", 1));
    inv.use_item("water").unwrap();
    assert_eq!(inv.entries.len(), 1);
    assert_eq!((inv.left, inv.right), (None, None));
}

#[test]
fn weight_and_volume_independently_reduce_load_factor() {
    let held = from_parts(vec![entry(1, "water", 1)], Some(1), None, 1000, 1000).unwrap();
    let stowed = from_parts(vec![entry(1, "water", 1)], None, None, 1000, 1000).unwrap();
    let lighter_limit = from_parts(vec![entry(1, "water", 1)], Some(1), None, 2000, 1000).unwrap();
    assert!(held.load_factor() < lighter_limit.load_factor());
    assert!(stowed.load_factor() < held.load_factor());
}

#[test]
fn from_loadout_equips_primary_weapon_and_rejects_bad_loadouts() {
    let custom = vec![
        LoadoutEntry {
            item_id: "rifle".into(),
            quantity: 1,
        },
        LoadoutEntry {
            item_id: "rifle-ammo".into(),
            quantity: 10,
        },
    ];
    let inv = Inventory::from_loadout(&custom, 20_000, 15_000).unwrap();
    assert_eq!(inv.held_weapon_spec().map(|w| w.id), Some("rifle"));
    assert_eq!(inv.count("rifle-ammo"), 10);

    let unarmed = vec![LoadoutEntry {
        item_id: "medical-supply".into(),
        quantity: 2,
    }];
    let medic = Inventory::from_loadout(&unarmed, 20_000, 15_000).unwrap();
    assert!(medic.held_weapon_spec().is_none());

    assert_eq!(
        Inventory::from_loadout(
            &[LoadoutEntry {
                item_id: "unknown".into(),
                quantity: 1,
            }],
            20_000,
            15_000,
        )
        .err(),
        Some(InventoryError::UnknownItem)
    );
    assert_eq!(
        Inventory::from_loadout(
            &[LoadoutEntry {
                item_id: "water".into(),
                quantity: 0,
            }],
            20_000,
            15_000,
        )
        .err(),
        Some(InventoryError::InvalidQuantity)
    );
    assert_eq!(
        Inventory::from_loadout(
            &[
                LoadoutEntry {
                    item_id: "water".into(),
                    quantity: 1,
                },
                LoadoutEntry {
                    item_id: "water".into(),
                    quantity: 1,
                },
            ],
            20_000,
            15_000,
        )
        .err(),
        Some(InventoryError::DuplicateItem)
    );
}

#[test]
fn can_use_and_totals_handle_overflow_and_corrupted_hands_without_panicking() {
    let mut inv = Inventory::default_infantry();
    // Volume sum overflow in can_use_item returns false instead of panicking.
    inv.stowed_volume_ml = u32::MAX;
    assert!(!inv.can_use("water"));

    // Broken hand reference returns false instead of panicking.
    let mut broken_hand = Inventory::default_infantry();
    broken_hand.left = Some(999);
    assert!(!broken_hand.can_use("water"));
    assert_eq!(broken_hand.totals(), Err(InventoryError::InvalidHands));

    // Exhausted split ID space prevents splitting multi-item stacks without panicking.
    let mut max_id = from_parts(
        vec![entry(u32::MAX, "water", 2)],
        None,
        None,
        10_000,
        10_000,
    )
    .unwrap();
    assert!(!max_id.can_use("water"));
    assert_eq!(max_id.use_item("water"), Err(InventoryError::Overflow));

    // Overflowing use counter returns false/Overflow instead of panicking.
    let mut max_uses = Inventory::default_infantry();
    max_uses.uses.push(UseRecord {
        item: ITEM_RIFLE_AMMO,
        count: u32::MAX,
    });
    assert!(!max_uses.can_use("rifle-ammo"));
    assert_eq!(
        max_uses.consume("rifle-ammo"),
        Err(InventoryError::Overflow)
    );

    // Weight addition overflow across two entries returns Err(Overflow).
    let mut overflow_sum = from_parts(vec![entry(1, "water", 1)], None, None, 1000, 1000).unwrap();
    overflow_sum.entries = vec![entry(1, "rifle", 600_000), entry(2, "rifle", 600_000)];
    assert_eq!(overflow_sum.totals(), Err(InventoryError::Overflow));
}
