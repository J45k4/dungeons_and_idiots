use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::items::{ACTIVE_SLOT_ORDER, GameCatalog, ItemInstance, StorageSlotKind};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Loadout {
    pub slots: BTreeMap<StorageSlotKind, Option<ItemInstance>>,
}

impl Default for Loadout {
    fn default() -> Self {
        let mut slots = BTreeMap::new();
        for slot in ACTIVE_SLOT_ORDER {
            slots.insert(slot, None);
        }
        Self { slots }
    }
}

impl Loadout {
    pub fn get(&self, slot: StorageSlotKind) -> Option<&ItemInstance> {
        self.slots.get(&slot).and_then(Option::as_ref)
    }

    pub fn remove(&mut self, slot: StorageSlotKind) -> Option<ItemInstance> {
        self.slots.get_mut(&slot).and_then(Option::take)
    }

    pub fn insert_exact(
        &mut self,
        slot: StorageSlotKind,
        item: ItemInstance,
        catalog: &GameCatalog,
    ) -> Result<Option<ItemInstance>, String> {
        if slot == StorageSlotKind::Stash {
            return Err("stash is not part of the active loadout".to_string());
        }

        let def = catalog.item(&item.def_id);
        if !def.allowed_slots.contains(&slot) {
            return Err(format!("{} cannot go into {:?}", def.name, slot));
        }

        let previous = self.slots.entry(slot).or_insert(None);
        Ok(previous.replace(item))
    }

    pub fn first_free_compatible_slot(
        &self,
        item: &ItemInstance,
        catalog: &GameCatalog,
    ) -> Option<StorageSlotKind> {
        let def = catalog.item(&item.def_id);
        ACTIVE_SLOT_ORDER.into_iter().find(|slot| {
            def.allowed_slots.contains(slot) && self.slots.get(slot).is_some_and(Option::is_none)
        })
    }

    pub fn add_to_first_free_slot(
        &mut self,
        item: ItemInstance,
        catalog: &GameCatalog,
    ) -> Result<StorageSlotKind, ItemInstance> {
        let Some(slot) = self.first_free_compatible_slot(&item, catalog) else {
            return Err(item);
        };

        self.slots.insert(slot, Some(item));
        Ok(slot)
    }

    pub fn items(&self) -> Vec<ItemInstance> {
        ACTIVE_SLOT_ORDER
            .into_iter()
            .filter_map(|slot| self.get(slot).cloned())
            .collect()
    }

    pub fn clear(&mut self) {
        for value in self.slots.values_mut() {
            *value = None;
        }
    }
}

#[derive(Resource, Debug, Default)]
pub struct InventoryPanel {
    pub visible: bool,
    pub selected_stash_index: usize,
    pub selected_slot_index: usize,
}

#[derive(Debug, Clone, Resource, Default)]
pub struct LastInventoryMessage(pub String);

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InventoryPanel>()
            .init_resource::<LastInventoryMessage>();
    }
}

pub fn selected_slot(panel: &InventoryPanel) -> StorageSlotKind {
    ACTIVE_SLOT_ORDER[panel.selected_slot_index % ACTIVE_SLOT_ORDER.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::GameCatalog;

    fn item(id: u64, def_id: &str) -> ItemInstance {
        ItemInstance {
            instance_id: id,
            def_id: def_id.to_string(),
        }
    }

    #[test]
    fn rejects_incompatible_equips() {
        let catalog = GameCatalog::default();
        let mut loadout = Loadout::default();

        let result = loadout.insert_exact(StorageSlotKind::Head, item(1, "rusty_sword"), &catalog);

        assert!(result.is_err());
        assert!(loadout.get(StorageSlotKind::Head).is_none());
    }

    #[test]
    fn fills_first_compatible_slot() {
        let catalog = GameCatalog::default();
        let mut loadout = Loadout::default();

        let slot = loadout
            .add_to_first_free_slot(item(1, "rusty_sword"), &catalog)
            .expect("sword should fit");

        assert_eq!(slot, StorageSlotKind::MainHand);
    }
}
