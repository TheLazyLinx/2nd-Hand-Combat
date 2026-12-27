//! Per-unit inventory storage, weight/volume capacity checks, hand slots, and atomic item use.
//! `registry.rs` holds the game-wide item specifications and `ItemId` lookups (`test_items.rs` the
//! test-only items); `mod.rs` the `Inventory` type, its construction from loadouts, capacity
//! totals, and read-only queries; `usage.rs` equipping, consuming, and use accounting, plus the
//! inventory snapshot.
//!
//! Invariant: hot-path operations resolve items through compact `ItemId` indices rather than
//! string lookups, and failed multi-step transitions roll back without mutating inventory state.

use crate::{
    definitions::{WeaponId, WeaponSpec, WEAPON_RIFLE},
    types::*,
};

mod registry;
#[cfg(test)]
mod test_items;
mod usage;
pub(crate) use registry::*;
#[cfg(test)]
pub(crate) use test_items::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InventoryError {
    UnknownItem,
    NotConsumable,
    Unavailable,
    Capacity,
    InvalidHands,
    InvalidEntry,
    DuplicateItem,
    InvalidQuantity,
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    id: u32,
    item: ItemId,
    quantity: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UseRecord {
    item: ItemId,
    count: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Inventory {
    entries: Vec<Entry>,
    left: Option<u32>,
    right: Option<u32>,
    uses: Vec<UseRecord>,
    max_weight: u32,
    max_volume: u32,
    next_id: Option<u32>,
    weight_grams: u32,
    stowed_volume_ml: u32,
    load_factor: f64,
    version: u32,
}

#[inline]
fn compute_load_factor(weight: u32, volume: u32, max_weight: u32, max_volume: u32) -> f64 {
    let weight_fraction = if max_weight == 0 {
        0.0
    } else {
        weight as f64 / max_weight as f64
    };
    let volume_fraction = if max_volume == 0 {
        0.0
    } else {
        volume as f64 / max_volume as f64
    };
    1.0 - 0.25 * weight_fraction - 0.15 * volume_fraction
}

impl Inventory {
    pub(crate) fn from_static_loadout(
        loadout: &[(ItemId, u32)],
        max_weight: u32,
        max_volume: u32,
    ) -> Result<Self, InventoryError> {
        let mut entries = Vec::with_capacity(loadout.len());
        for (i, &(item, quantity)) in loadout.iter().enumerate() {
            if quantity == 0 {
                return Err(InventoryError::InvalidQuantity);
            }
            if entries.iter().any(|existing: &Entry| existing.item == item) {
                return Err(InventoryError::DuplicateItem);
            }
            entries.push(Entry {
                id: i as u32 + 1,
                item,
                quantity,
            });
        }
        Self::build_with_default_equip(entries, max_weight, max_volume)
    }

    pub(crate) fn from_loadout(
        loadout: &[LoadoutEntry],
        max_weight: u32,
        max_volume: u32,
    ) -> Result<Self, InventoryError> {
        let mut entries = Vec::with_capacity(loadout.len());
        for (i, entry) in loadout.iter().enumerate() {
            let item = item_id_by_str(&entry.item_id)?;
            if entry.quantity == 0 {
                return Err(InventoryError::InvalidQuantity);
            }
            if entries.iter().any(|existing: &Entry| existing.item == item) {
                return Err(InventoryError::DuplicateItem);
            }
            entries.push(Entry {
                id: i as u32 + 1,
                item,
                quantity: entry.quantity,
            });
        }
        Self::build_with_default_equip(entries, max_weight, max_volume)
    }

    fn build_with_default_equip(
        mut entries: Vec<Entry>,
        max_weight: u32,
        max_volume: u32,
    ) -> Result<Self, InventoryError> {
        let mut left = None;
        let mut right = None;
        if let Some(index) = entries.iter().position(|e| {
            let s = item_spec(e.item);
            s.weapon.is_some() && s.hands > 0
        }) {
            let hands = item_spec(entries[index].item).hands;
            if hands > 2 {
                return Err(InventoryError::InvalidHands);
            }
            let equipped_id = if entries[index].quantity == 1 {
                entries[index].id
            } else {
                let next_id = entries
                    .iter()
                    .map(|e| e.id)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or(InventoryError::Overflow)?;
                entries[index].quantity -= 1;
                let item = entries[index].item;
                entries.push(Entry {
                    id: next_id,
                    item,
                    quantity: 1,
                });
                next_id
            };
            if hands == 2 {
                left = Some(equipped_id);
                right = Some(equipped_id);
            } else {
                right = Some(equipped_id);
            }
        }
        Self::from_entries(entries, left, right, max_weight, max_volume)
    }

    pub(crate) fn default_infantry() -> Self {
        let spec = crate::definitions::default_unit_spec();
        Self::from_static_loadout(
            spec.default_loadout,
            spec.max_weight_grams,
            spec.max_stowed_volume_ml,
        )
        .expect("default infantry inventory must be valid")
    }

    fn from_entries(
        entries: Vec<Entry>,
        left: Option<u32>,
        right: Option<u32>,
        max_weight: u32,
        max_volume: u32,
    ) -> Result<Self, InventoryError> {
        let next_id = entries
            .iter()
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0)
            .checked_add(1);
        let mut inventory = Self {
            entries,
            left,
            right,
            uses: Vec::new(),
            max_weight,
            max_volume,
            next_id,
            weight_grams: 0,
            stowed_volume_ml: 0,
            load_factor: 1.0,
            version: 1,
        };
        inventory.validate()?;
        Ok(inventory)
    }

    fn totals(&self) -> Result<(u32, u32), InventoryError> {
        let (mut weight, mut volume) = (0u32, 0u32);
        for (index, entry) in self.entries.iter().enumerate() {
            let d = item_spec(entry.item);
            if self.entries[..index]
                .iter()
                .any(|other| other.id == entry.id)
            {
                return Err(InventoryError::InvalidEntry);
            }
            let held = self.left == Some(entry.id) || self.right == Some(entry.id);
            if held
                && (entry.quantity != 1
                    || d.hands == 0
                    || (d.hands == 2
                        && (self.left != Some(entry.id) || self.right != Some(entry.id)))
                    || (d.hands == 1
                        && self.left == Some(entry.id)
                        && self.right == Some(entry.id)))
            {
                return Err(InventoryError::InvalidHands);
            }
            weight = weight
                .checked_add(
                    d.mass
                        .checked_mul(entry.quantity)
                        .ok_or(InventoryError::Overflow)?,
                )
                .ok_or(InventoryError::Overflow)?;
            volume = volume
                .checked_add(
                    d.volume
                        .checked_mul(if held { 0 } else { entry.quantity })
                        .ok_or(InventoryError::Overflow)?,
                )
                .ok_or(InventoryError::Overflow)?;
        }
        for id in [self.left, self.right].into_iter().flatten() {
            if !self.entries.iter().any(|entry| entry.id == id) {
                return Err(InventoryError::InvalidHands);
            }
        }
        Ok((weight, volume))
    }

    fn validate(&mut self) -> Result<(), InventoryError> {
        let (weight, volume) = self.totals()?;
        if weight > self.max_weight || volume > self.max_volume {
            return Err(InventoryError::Capacity);
        }
        self.weight_grams = weight;
        self.stowed_volume_ml = volume;
        self.load_factor = compute_load_factor(weight, volume, self.max_weight, self.max_volume);
        Ok(())
    }

    pub(crate) fn count_item(&self, item: ItemId) -> u32 {
        self.entries
            .iter()
            .filter(|e| e.item == item)
            .fold(0u32, |acc, e| acc.saturating_add(e.quantity))
    }

    /// Carried items in the `Blade` category (sabres and swords, ADR 0017).
    pub(crate) fn blade_items(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.entries
            .iter()
            .filter(|e| e.quantity > 0 && item_spec(e.item).category == ItemCategory::Blade)
            .map(|e| e.item)
    }

    pub(crate) fn weapon_entries(&self) -> Vec<(u32, WeaponId)> {
        self.entries
            .iter()
            .filter_map(|e| {
                let weapon = item_spec(e.item).weapon?;
                (e.quantity > 0).then_some((e.id, weapon))
            })
            .collect()
    }

    pub(crate) fn held_weapon_entry(&self) -> Option<(u32, WeaponId)> {
        [self.left, self.right]
            .into_iter()
            .flatten()
            .find_map(|id| {
                let entry = self.entries.iter().find(|entry| entry.id == id)?;
                let weapon = item_spec(entry.item).weapon?;
                Some((entry.id, weapon))
            })
    }

    pub(crate) fn held_weapon_spec(&self) -> Option<&'static WeaponSpec> {
        self.held_weapon_entry()
            .map(|(_, weapon_id)| crate::definitions::weapon_spec(weapon_id))
    }

    pub(crate) fn find_usable_category(&self, category: ItemCategory) -> Option<ItemId> {
        self.entries.iter().find_map(|entry| {
            (item_spec(entry.item).category == category && self.can_use_item(entry.item))
                .then_some(entry.item)
        })
    }

    #[inline]
    pub(crate) fn load_factor(&self) -> f64 {
        self.load_factor
    }

    #[inline]
    pub(crate) fn version(&self) -> u32 {
        self.version
    }
}

#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
