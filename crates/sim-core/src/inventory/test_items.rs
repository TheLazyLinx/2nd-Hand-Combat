//! Test-only item registry: specs for the test weapons and bayonet, appended after every
//! production item so production `ItemId`s are the same in test and release builds.

use super::*;
use crate::definitions::{WEAPON_TEST_BAYONET_RIFLE, WEAPON_TEST_CARBINE, WEAPON_TEST_RIFLE};

pub(crate) const ITEM_TEST_CARBINE: ItemId = item_id("test-carbine");
pub(crate) const ITEM_TEST_BAYONET_RIFLE: ItemId = item_id("test-bayonet-rifle");
pub(crate) const ITEM_TEST_BAYONET: ItemId = item_id("test-bayonet");
pub(crate) const ITEM_TEST_RIFLE: ItemId = item_id("test-rifle");

pub(super) const TEST_ITEMS: [ItemSpec; 4] = [
    ItemSpec {
        id: "test-carbine",
        name: "Test carbine",
        category: ItemCategory::Weapon,
        mass: 3000,
        volume: 4500,
        hands: 2,
        weapon: Some(WEAPON_TEST_CARBINE),
        length_mm: 1000,
        width_mm: 120,
    },
    ItemSpec {
        id: "test-bayonet-rifle",
        name: "Test bayonet rifle",
        category: ItemCategory::Weapon,
        mass: 4000,
        volume: 6000,
        hands: 2,
        weapon: Some(WEAPON_TEST_BAYONET_RIFLE),
        length_mm: 1250,
        width_mm: 130,
    },
    ItemSpec {
        id: "test-bayonet",
        name: "Test bayonet",
        category: ItemCategory::Bayonet,
        mass: 500,
        volume: 400,
        hands: 0,
        weapon: None,
        length_mm: 500,
        width_mm: 30,
    },
    ItemSpec {
        id: "test-rifle",
        name: "Test rifle",
        category: ItemCategory::Weapon,
        mass: 4000,
        volume: 6000,
        hands: 2,
        weapon: Some(WEAPON_TEST_RIFLE),
        length_mm: 1250,
        width_mm: 130,
    },
];
