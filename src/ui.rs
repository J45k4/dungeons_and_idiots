use bevy::prelude::*;

use crate::app_state::GameState;
use crate::dungeon::{CurrentRun, RunBanner};
use crate::inventory::{InventoryPanel, LastInventoryMessage};
use crate::items::{ACTIVE_SLOT_ORDER, StorageSlotKind};
use crate::save::ProfileSave;

#[derive(Component)]
struct HudRoot;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(Update, update_hud_text);
    }
}

fn setup_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        HudRoot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(14.0),
            top: Val::Px(14.0),
            ..default()
        },
        Text::new("booting"),
        TextFont {
            font: asset_server.load("fonts/Geneva.ttf"),
            font_size: 18.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Name::new("HudRoot"),
    ));
}

fn update_hud_text(
    state: Res<State<GameState>>,
    profile: Option<Res<ProfileSave>>,
    current_run: Res<CurrentRun>,
    panel: Res<InventoryPanel>,
    last_message: Res<LastInventoryMessage>,
    banner: Res<RunBanner>,
    mut query: Query<&mut Text, With<HudRoot>>,
) {
    let Ok(mut text) = query.get_single_mut() else {
        return;
    };

    let profile = profile.as_deref();
    let loadout = profile.map(|profile| &profile.home_loadout);
    let stash_count = profile.map(|profile| profile.stash.len()).unwrap_or(0);

    let run_line = current_run
        .0
        .as_ref()
        .map(|run| format!("Run floor: {}", run.current_floor))
        .unwrap_or_else(|| "Run floor: none".to_string());

    let selected_slot = ACTIVE_SLOT_ORDER[panel.selected_slot_index % ACTIVE_SLOT_ORDER.len()];
    let slot_lines = ACTIVE_SLOT_ORDER
        .iter()
        .map(|slot| {
            let item_name = match (current_run.0.as_ref(), loadout) {
                (Some(run), _) => run
                    .active_loadout
                    .get(*slot)
                    .map(|item| item.def_id.clone())
                    .unwrap_or_else(|| "-".to_string()),
                (None, Some(loadout)) => loadout
                    .get(*slot)
                    .map(|item| item.def_id.clone())
                    .unwrap_or_else(|| "-".to_string()),
                _ => "-".to_string(),
            };
            format!("{slot:?}: {item_name}")
        })
        .collect::<Vec<_>>()
        .join("\n");

    text.0 = format!(
        "State: {:?}\n{}\nStash items: {}\nInventory: {} ({selected_slot:?})\n{}\n\nControls\nWASD move, mouse turn\nLMB/RMB swing hands\nF interact\nTab toggle inventory\nArrows navigate inventory\nEnter equip selected stash item\nBackspace stash selected slot\n\n{}\n{}",
        state.get(),
        run_line,
        stash_count,
        if panel.visible { "open" } else { "closed" },
        slot_lines,
        last_message.0,
        banner.0
    );
}

#[allow(dead_code)]
fn _slot_label(slot: StorageSlotKind) -> &'static str {
    match slot {
        StorageSlotKind::LeftHip => "Left Hip",
        StorageSlotKind::RightHip => "Right Hip",
        StorageSlotKind::Back => "Back",
        StorageSlotKind::Head => "Head",
        StorageSlotKind::Chest => "Chest",
        StorageSlotKind::MainHand => "Main Hand",
        StorageSlotKind::OffHand => "Off Hand",
        StorageSlotKind::Stash => "Stash",
    }
}
