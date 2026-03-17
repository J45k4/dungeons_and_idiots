use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::app_state::GameState;
use crate::inventory::Loadout;
use crate::items::{GameCatalog, ItemInstance};

pub const SAVE_PATH: &str = "save/profile.json";

#[derive(Debug, Clone, Serialize, Deserialize, Resource, PartialEq)]
pub struct ProfileSave {
    pub stash: Vec<ItemInstance>,
    pub home_loadout: Loadout,
    pub runs_completed: u32,
    pub deaths: u32,
    pub successful_extractions: u32,
}

#[derive(Debug, Clone, Copy, Event, Default)]
pub struct ProfileDirty;

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Boot), load_or_create_profile)
            .add_systems(Update, persist_dirty_profile);
    }
}

pub fn default_profile() -> ProfileSave {
    ProfileSave {
        stash: vec![
            ItemInstance {
                instance_id: 1,
                def_id: "rusty_sword".to_string(),
            },
            ItemInstance {
                instance_id: 2,
                def_id: "miner_helm".to_string(),
            },
            ItemInstance {
                instance_id: 3,
                def_id: "leather_coat".to_string(),
            },
            ItemInstance {
                instance_id: 4,
                def_id: "bone_dagger".to_string(),
            },
        ],
        home_loadout: Loadout::default(),
        runs_completed: 0,
        deaths: 0,
        successful_extractions: 0,
    }
}

pub fn write_profile(profile: &ProfileSave) {
    let path = Path::new(SAVE_PATH);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let json = serde_json::to_string_pretty(profile).expect("profile should serialize");
    fs::write(path, json).expect("profile should write");
}

fn load_or_create_profile(
    mut commands: Commands,
    catalog: Res<GameCatalog>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let _ = &catalog;

    let profile = fs::read_to_string(SAVE_PATH)
        .ok()
        .and_then(|content| serde_json::from_str::<ProfileSave>(&content).ok())
        .unwrap_or_else(default_profile);

    commands.insert_resource(profile);
    next_state.set(GameState::Home);
}

fn persist_dirty_profile(
    mut dirty_events: EventReader<ProfileDirty>,
    profile: Option<Res<ProfileSave>>,
) {
    if dirty_events.is_empty() {
        return;
    }
    dirty_events.clear();

    if let Some(profile) = profile {
        write_profile(&profile);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_has_safe_stash_items() {
        let profile = default_profile();
        assert!(!profile.stash.is_empty());
        assert!(profile.home_loadout.items().is_empty());
    }
}
