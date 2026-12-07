//! Equipping, consuming, and using items with rollback on failure, use accounting, and the
//! inventory snapshot.

use super::*;

impl Inventory {
    pub(super) fn stow_all(&mut self) -> Result<(), InventoryError> {
        let mut candidate = self.clone();
        candidate.left = None;
        candidate.right = None;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(super) fn equip(&mut self, id: u32, hand: bool) -> Result<u32, InventoryError> {
        let mut candidate = self.clone();
        let equipped = candidate.equip_inner(id, hand)?;
        *self = candidate;
        Ok(equipped)
    }

    pub(super) fn equip_inner(&mut self, id: u32, hand: bool) -> Result<u32, InventoryError> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(InventoryError::InvalidEntry)?;
        let hands = item_spec(self.entries[index].item).hands;
        if hands == 0 || self.entries[index].quantity == 0 {
            return Err(InventoryError::Unavailable);
        }
        if (hands == 2 && (self.left.is_some() || self.right.is_some()))
            || (hand && self.left.is_some())
            || (!hand && self.right.is_some())
        {
            return Err(InventoryError::InvalidHands);
        }
        let equipped = if self.entries[index].quantity == 1 {
            id
        } else {
            let next_id = self.next_id.ok_or(InventoryError::Overflow)?;
            self.next_id = next_id.checked_add(1);
            self.entries[index].quantity -= 1;
            let item = self.entries[index].item;
            self.entries.push(Entry {
                id: next_id,
                item,
                quantity: 1,
            });
            next_id
        };
        if hands == 2 {
            self.left = Some(equipped);
            self.right = Some(equipped);
        } else if hand {
            self.left = Some(equipped);
        } else {
            self.right = Some(equipped);
        }
        self.validate()?;
        Ok(equipped)
    }

    pub(super) fn record_use(&mut self, item: ItemId) -> Result<(), InventoryError> {
        if let Some(used) = self.uses.iter_mut().find(|used| used.item == item) {
            used.count = used.count.checked_add(1).ok_or(InventoryError::Overflow)?;
        } else {
            self.uses.push(UseRecord { item, count: 1 });
        }
        self.version = self.version.wrapping_add(1);
        if self.version == 0 {
            self.version = 1;
        }
        Ok(())
    }

    pub(crate) fn record_ammo_use(&mut self, item: ItemId) {
        let _ = self.record_use(item);
    }

    /// Removes one stowed consumable (updating weight, volume, load factor, and version)
    /// without incrementing `uses` (used when loading carried rounds into a weapon magazine).
    pub(crate) fn take_stowed_consumable(&mut self, item_id: ItemId) -> Result<(), InventoryError> {
        self.consume_item_inner(item_id, false)
    }

    pub(crate) fn consume_item(&mut self, item_id: ItemId) -> Result<(), InventoryError> {
        self.consume_item_inner(item_id, true)
    }

    pub(super) fn consume_item_inner(
        &mut self,
        item_id: ItemId,
        track_use: bool,
    ) -> Result<(), InventoryError> {
        let item = item_spec(item_id);
        if !item.category.consumable() {
            return Err(InventoryError::NotConsumable);
        }
        let idx = self
            .entries
            .iter()
            .position(|entry| {
                entry.item == item_id
                    && entry.quantity > 0
                    && self.left != Some(entry.id)
                    && self.right != Some(entry.id)
            })
            .ok_or(InventoryError::Unavailable)?;
        if track_use {
            if let Some(used) = self.uses.iter().find(|used| used.item == item_id) {
                used.count.checked_add(1).ok_or(InventoryError::Overflow)?;
            }
        }
        let next_weight = self
            .weight_grams
            .checked_sub(item.mass)
            .ok_or(InventoryError::Overflow)?;
        let next_volume = self
            .stowed_volume_ml
            .checked_sub(item.volume)
            .ok_or(InventoryError::Overflow)?;
        self.entries[idx].quantity -= 1;
        self.weight_grams = next_weight;
        self.stowed_volume_ml = next_volume;
        self.load_factor = compute_load_factor(
            self.weight_grams,
            self.stowed_volume_ml,
            self.max_weight,
            self.max_volume,
        );
        if track_use {
            self.record_use(item_id)?;
        } else {
            self.version = self.version.wrapping_add(1);
            if self.version == 0 {
                self.version = 1;
            }
        }
        Ok(())
    }

    pub(crate) fn can_use_item(&self, item_id: ItemId) -> bool {
        let item = item_spec(item_id);
        if !item.category.consumable() {
            return false;
        }
        let entry = if item.hands == 0 {
            self.entries.iter().find(|entry| {
                entry.item == item_id
                    && entry.quantity > 0
                    && self.left != Some(entry.id)
                    && self.right != Some(entry.id)
            })
        } else {
            self.entries
                .iter()
                .find(|entry| entry.item == item_id && entry.quantity > 0)
        };
        let Some(entry) = entry else { return false };
        if item.hands != 0 {
            let mut stowed = self.stowed_volume_ml;
            for (index, held_id) in [self.left, self.right]
                .into_iter()
                .enumerate()
                .filter_map(|(index, id)| id.map(|id| (index, id)))
            {
                if index == 1 && self.left == Some(held_id) {
                    continue;
                }
                let Some(held) = self.entries.iter().find(|entry| entry.id == held_id) else {
                    return false;
                };
                let Some(next) = stowed.checked_add(item_spec(held.item).volume) else {
                    return false;
                };
                stowed = next;
            }
            if stowed > self.max_volume {
                return false;
            }
            if self.left == Some(entry.id) || self.right == Some(entry.id) {
                return false;
            }
            if entry.quantity > 1 && self.next_id.is_none() {
                return false;
            }
        }
        if let Some(used) = self.uses.iter().find(|used| used.item == item_id) {
            if used.count.checked_add(1).is_none() {
                return false;
            }
        }
        true
    }

    pub(crate) fn use_item_by_id(&mut self, item_id: ItemId) -> Result<(), InventoryError> {
        let item = item_spec(item_id);
        if !item.category.consumable() {
            return Err(InventoryError::NotConsumable);
        }
        if item.hands == 0 {
            return self.consume_item(item_id);
        }
        let mut candidate = self.clone();
        let original_left = candidate.left;
        let original_right = candidate.right;
        candidate.stow_all()?;
        let entry_id = candidate
            .entries
            .iter()
            .find(|entry| entry.item == item_id && entry.quantity > 0)
            .ok_or(InventoryError::Unavailable)?
            .id;
        let held = candidate.equip(entry_id, true)?;
        let entry = candidate
            .entries
            .iter_mut()
            .find(|entry| entry.id == held)
            .ok_or(InventoryError::InvalidEntry)?;
        entry.quantity = 0;
        // A split entry is temporary; its original stack retains its identity.
        if held != entry_id {
            candidate.entries.retain(|entry| entry.id != held);
        }
        candidate.left = None;
        candidate.right = None;
        candidate.validate()?;
        candidate.record_use(item_id)?;
        if let Some(id) = original_left {
            candidate.equip(id, true)?;
        }
        if let Some(id) = original_right {
            if original_left != Some(id) {
                candidate.equip(id, false)?;
            }
        }
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(crate) fn snapshot(&self) -> InventorySnapshot {
        InventorySnapshot {
            entries: self
                .entries
                .iter()
                .map(|e| InventoryEntry {
                    id: e.id,
                    item_id: item_spec(e.item).id.into(),
                    quantity: e.quantity,
                })
                .collect(),
            left_hand: self.left,
            right_hand: self.right,
            weight_grams: self.weight_grams,
            stowed_volume_ml: self.stowed_volume_ml,
            max_weight_grams: self.max_weight,
            max_stowed_volume_ml: self.max_volume,
            load_factor: self.load_factor,
            uses: self
                .uses
                .iter()
                .map(|u| ItemUse {
                    item_id: item_spec(u.item).id.into(),
                    count: u.count,
                })
                .collect(),
        }
    }
}
