//! Game-wide item specifications (`ITEMS`, no starting quantities), typed `ItemId` constants,
//! and item lookups by ID, weapon, and string ID.
//!
//! Invariants:
//! - `ITEMS` is composed once, in order, from `ITEM_PARTS`; an `ItemId` is a position in it.
//! - IDs are derived from string IDs at compile time (`item_id`), never numbered by hand. An unknown
//!   or duplicated string ID fails the build.
//! - Test-only items are the last part, so production IDs are identical in test and release builds.
//! - `ItemId` can only be made here, so every `ItemId` indexes a real entry.

use super::*;
use crate::const_table::{join, part_total, str_eq};

/// Typed index into `ITEMS`. Built only by `item_id` and `item_id_by_str`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ItemId(usize);

pub(crate) const ITEM_RIFLE: ItemId = item_id("rifle");
pub(crate) const ITEM_RIFLE_AMMO: ItemId = item_id("rifle-ammo");
#[cfg(test)]
pub(crate) const ITEM_FRAG_GRENADE: ItemId = item_id("frag-grenade");
pub(crate) const ITEM_ENTRENCHING_TOOL: ItemId = item_id("entrenching-tool");
pub(crate) const ITEM_MEDICAL_SUPPLY: ItemId = item_id("medical-supply");
pub(crate) const ITEM_RATION: ItemId = item_id("ration");
pub(crate) const ITEM_WATER: ItemId = item_id("water");
pub(crate) const ITEM_BAYONET: ItemId = item_id("bayonet");

#[derive(Clone, Copy)]
pub(crate) struct ItemSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: ItemCategory,
    pub mass: u32,
    pub volume: u32,
    pub hands: u32,
    pub weapon: Option<WeaponId>,
    /// Physical length (mm) for melee reach and future terrain collision (ADR 0017 §8).
    pub length_mm: u32,
    /// Largest cross-section, "bulk" (mm); reserved for future collision (ADR 0017 §8).
    pub width_mm: u32,
}

/// Legacy and general items, ahead of the 1914 catalog.
const CORE_ITEMS: [ItemSpec; 7] = [
    ItemSpec {
        id: "rifle",
        name: "Rifle",
        category: ItemCategory::Weapon,
        mass: 4000,
        volume: 6000,
        hands: 2,
        weapon: Some(WEAPON_RIFLE),
        length_mm: 1303,
        width_mm: 130,
    },
    ItemSpec {
        id: "rifle-ammo",
        name: "Rifle rounds",
        category: ItemCategory::Ammo,
        mass: 12,
        volume: 15,
        hands: 0,
        weapon: None,
        length_mm: 70,
        width_mm: 12,
    },
    ItemSpec {
        id: "frag-grenade",
        name: "Frag grenade",
        category: ItemCategory::Grenade,
        mass: 400,
        volume: 400,
        hands: 1,
        weapon: None,
        length_mm: 130,
        width_mm: 60,
    },
    ItemSpec {
        id: "entrenching-tool",
        name: "Entrenching tool",
        category: ItemCategory::Tool,
        mass: 1000,
        volume: 1000,
        hands: 2,
        weapon: None,
        length_mm: 600,
        width_mm: 150,
    },
    ItemSpec {
        id: "medical-supply",
        name: "Medical supply",
        category: ItemCategory::Medical,
        mass: 500,
        volume: 600,
        hands: 2,
        weapon: None,
        length_mm: 150,
        width_mm: 100,
    },
    ItemSpec {
        id: "ration",
        name: "Ration",
        category: ItemCategory::Ration,
        mass: 500,
        volume: 800,
        hands: 1,
        weapon: None,
        length_mm: 150,
        width_mm: 80,
    },
    ItemSpec {
        id: "water",
        name: "Water",
        category: ItemCategory::Water,
        mass: 500,
        volume: 500,
        hands: 1,
        weapon: None,
        length_mm: 250,
        width_mm: 90,
    },
];

/// Items added after the 1914 catalog. New items go in a part at the end, so earlier IDs never move.
const LATER_ITEMS: [ItemSpec; 1] = [ItemSpec {
    id: "bayonet",
    name: "Bayonet",
    category: ItemCategory::Bayonet,
    mass: 620,
    volume: 500,
    hands: 0,
    weapon: None,
    length_mm: 640,
    width_mm: 30,
}];

#[cfg(test)]
const TEST_ITEMS: &[ItemSpec] = &super::test_items::TEST_ITEMS;
#[cfg(not(test))]
const TEST_ITEMS: &[ItemSpec] = &[];

/// The registry's parts in `ItemId` order.
const ITEM_PARTS: &[&[ItemSpec]] = &[
    &CORE_ITEMS,
    &crate::definitions::ww1::ITEMS,
    &LATER_ITEMS,
    &crate::definitions::ww1::ADDED_ITEMS,
    TEST_ITEMS,
];

pub(super) const ITEMS: [ItemSpec; part_total(ITEM_PARTS)] = join(ITEM_PARTS);

/// Compile-time `ItemId` for a string ID. Fails the build if no item has that ID.
pub(crate) const fn item_id(id: &str) -> ItemId {
    let mut i = 0;
    while i < ITEMS.len() {
        if str_eq(ITEMS[i].id, id) {
            return ItemId(i);
        }
        i += 1;
    }
    panic!("unknown item id");
}

// Duplicate string IDs would make `item_id` and `item_id_by_str` ambiguous.
const _: () = {
    let mut i = 0;
    while i < ITEMS.len() {
        let mut j = i + 1;
        while j < ITEMS.len() {
            assert!(!str_eq(ITEMS[i].id, ITEMS[j].id), "duplicate item id");
            j += 1;
        }
        i += 1;
    }
};

#[inline]
pub(crate) fn item_spec(id: ItemId) -> &'static ItemSpec {
    &ITEMS[id.0]
}

/// The catalog item that carries a weapon (for its physical length).
pub(crate) fn weapon_item(weapon: WeaponId) -> Option<&'static ItemSpec> {
    ITEMS.iter().find(|item| item.weapon == Some(weapon))
}

pub(crate) fn item_id_by_str(id: &str) -> Result<ItemId, InventoryError> {
    ITEMS
        .iter()
        .position(|item| item.id == id)
        .map(ItemId)
        .ok_or(InventoryError::UnknownItem)
}

pub(crate) fn items() -> Vec<ItemDefinition> {
    ITEMS
        .iter()
        .map(|d| ItemDefinition {
            id: d.id.into(),
            name: d.name.into(),
            category: d.category,
            mass_grams: d.mass,
            volume_ml: d.volume,
            hands_required: d.hands,
            length_mm: d.length_mm,
            width_mm: d.width_mm,
            weapon_id: d
                .weapon
                .map(|w| crate::definitions::weapon_spec(w).id.to_owned()),
        })
        .collect()
}
