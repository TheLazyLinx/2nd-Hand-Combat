//! Test-only inventory helpers that name items by string ID.

use super::*;

impl Inventory {
    pub(crate) fn count(&self, id: &str) -> u32 {
        item_id_by_str(id)
            .map(|item| self.count_item(item))
            .unwrap_or(0)
    }

    pub(crate) fn can_use(&self, id: &str) -> bool {
        item_id_by_str(id)
            .map(|item| self.can_use_item(item))
            .unwrap_or(false)
    }

    pub(crate) fn consume(&mut self, id: &str) -> Result<(), InventoryError> {
        let item = item_id_by_str(id)?;
        self.consume_item(item)
    }

    pub(crate) fn use_item(&mut self, id: &str) -> Result<(), InventoryError> {
        let item = item_id_by_str(id)?;
        self.use_item_by_id(item)
    }
}
