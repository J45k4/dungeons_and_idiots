use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum StorageSlotKind {
    LeftHip,
    RightHip,
    Back,
    Head,
    Chest,
    MainHand,
    OffHand,
    Stash,
}

pub const ACTIVE_SLOT_ORDER: [StorageSlotKind; 7] = [
    StorageSlotKind::MainHand,
    StorageSlotKind::OffHand,
    StorageSlotKind::Head,
    StorageSlotKind::Chest,
    StorageSlotKind::LeftHip,
    StorageSlotKind::RightHip,
    StorageSlotKind::Back,
];

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum ItemClass {
    Sword,
    Axe,
    Dagger,
    Helmet,
    Armor,
    Trinket,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CombatStats {
    pub damage: f32,
    pub reach: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub class: ItemClass,
    pub allowed_slots: &'static [StorageSlotKind],
    pub stackable: bool,
    pub combat: Option<CombatStats>,
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnemyDef {
    pub id: &'static str,
    pub name: &'static str,
    pub max_health: f32,
    pub speed: f32,
    pub attack_damage: f32,
    pub attack_cadence: f32,
    pub attack_range: f32,
    pub loot_table: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomTemplate {
    pub id: &'static str,
    pub width: f32,
    pub depth: f32,
    pub tags: &'static [&'static str],
    pub spawn_count: usize,
    pub min_depth: u32,
    pub max_depth: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemInstance {
    pub instance_id: u64,
    pub def_id: String,
}

#[derive(Resource, Debug, Clone)]
pub struct GameCatalog {
    pub items: BTreeMap<&'static str, ItemDef>,
    pub enemies: BTreeMap<&'static str, EnemyDef>,
    pub rooms: Vec<RoomTemplate>,
}

impl GameCatalog {
    pub fn item(&self, id: &str) -> &ItemDef {
        self.items
            .get(id)
            .unwrap_or_else(|| panic!("missing item def `{id}`"))
    }

    pub fn enemy(&self, id: &str) -> &EnemyDef {
        self.enemies
            .get(id)
            .unwrap_or_else(|| panic!("missing enemy def `{id}`"))
    }
}

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameCatalog::default());
    }
}

impl Default for GameCatalog {
    fn default() -> Self {
        let items = BTreeMap::from([
            (
                "rusty_sword",
                ItemDef {
                    id: "rusty_sword",
                    name: "Rusty Sword",
                    class: ItemClass::Sword,
                    allowed_slots: &[
                        StorageSlotKind::MainHand,
                        StorageSlotKind::OffHand,
                        StorageSlotKind::LeftHip,
                        StorageSlotKind::RightHip,
                        StorageSlotKind::Back,
                    ],
                    stackable: false,
                    combat: Some(CombatStats {
                        damage: 18.0,
                        reach: 2.0,
                    }),
                    value: 8,
                },
            ),
            (
                "grave_axe",
                ItemDef {
                    id: "grave_axe",
                    name: "Grave Axe",
                    class: ItemClass::Axe,
                    allowed_slots: &[
                        StorageSlotKind::MainHand,
                        StorageSlotKind::Back,
                        StorageSlotKind::RightHip,
                    ],
                    stackable: false,
                    combat: Some(CombatStats {
                        damage: 24.0,
                        reach: 1.8,
                    }),
                    value: 12,
                },
            ),
            (
                "bone_dagger",
                ItemDef {
                    id: "bone_dagger",
                    name: "Bone Dagger",
                    class: ItemClass::Dagger,
                    allowed_slots: &[
                        StorageSlotKind::MainHand,
                        StorageSlotKind::OffHand,
                        StorageSlotKind::LeftHip,
                        StorageSlotKind::RightHip,
                    ],
                    stackable: false,
                    combat: Some(CombatStats {
                        damage: 12.0,
                        reach: 1.4,
                    }),
                    value: 6,
                },
            ),
            (
                "miner_helm",
                ItemDef {
                    id: "miner_helm",
                    name: "Miner Helm",
                    class: ItemClass::Helmet,
                    allowed_slots: &[StorageSlotKind::Head],
                    stackable: false,
                    combat: None,
                    value: 7,
                },
            ),
            (
                "leather_coat",
                ItemDef {
                    id: "leather_coat",
                    name: "Leather Coat",
                    class: ItemClass::Armor,
                    allowed_slots: &[StorageSlotKind::Chest],
                    stackable: false,
                    combat: None,
                    value: 10,
                },
            ),
            (
                "charred_idol",
                ItemDef {
                    id: "charred_idol",
                    name: "Charred Idol",
                    class: ItemClass::Trinket,
                    allowed_slots: &[
                        StorageSlotKind::LeftHip,
                        StorageSlotKind::RightHip,
                        StorageSlotKind::Back,
                    ],
                    stackable: false,
                    combat: None,
                    value: 15,
                },
            ),
        ]);

        let enemies = BTreeMap::from([
            (
                "skeleton",
                EnemyDef {
                    id: "skeleton",
                    name: "Skeleton",
                    max_health: 32.0,
                    speed: 2.2,
                    attack_damage: 10.0,
                    attack_cadence: 1.1,
                    attack_range: 1.4,
                    loot_table: "bones",
                },
            ),
            (
                "crawler",
                EnemyDef {
                    id: "crawler",
                    name: "Crawler",
                    max_health: 24.0,
                    speed: 3.1,
                    attack_damage: 7.0,
                    attack_cadence: 0.85,
                    attack_range: 1.0,
                    loot_table: "trinkets",
                },
            ),
            (
                "warden",
                EnemyDef {
                    id: "warden",
                    name: "Warden",
                    max_health: 56.0,
                    speed: 1.8,
                    attack_damage: 16.0,
                    attack_cadence: 1.6,
                    attack_range: 1.6,
                    loot_table: "metal",
                },
            ),
        ]);

        let rooms = vec![
            RoomTemplate {
                id: "entry_hall",
                width: 18.0,
                depth: 18.0,
                tags: &["entry"],
                spawn_count: 0,
                min_depth: 0,
                max_depth: 20,
            },
            RoomTemplate {
                id: "fight_pit",
                width: 20.0,
                depth: 20.0,
                tags: &["combat"],
                spawn_count: 2,
                min_depth: 0,
                max_depth: 20,
            },
            RoomTemplate {
                id: "crypt_passage",
                width: 16.0,
                depth: 24.0,
                tags: &["combat", "narrow"],
                spawn_count: 2,
                min_depth: 1,
                max_depth: 20,
            },
            RoomTemplate {
                id: "warden_chamber",
                width: 24.0,
                depth: 24.0,
                tags: &["bossish"],
                spawn_count: 1,
                min_depth: 1,
                max_depth: 20,
            },
        ];

        Self {
            items,
            enemies,
            rooms,
        }
    }
}
