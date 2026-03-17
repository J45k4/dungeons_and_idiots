pub mod ai;
pub mod app_state;
pub mod combat;
pub mod dungeon;
pub mod input;
pub mod inventory;
pub mod items;
pub mod physics;
pub mod player_rig;
pub mod save;
pub mod ui;

use bevy::prelude::*;
use bevy::scene::SceneSpawner;
use bevy::window::{CursorGrabMode, PrimaryWindow, Window, WindowPlugin};

use app_state::GameState;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum AppMode {
    Full,
    Headless,
}

#[derive(Resource, Debug, Clone, Copy, Eq, PartialEq)]
pub struct RuntimeMode {
    pub full: bool,
}

pub fn build_app(mode: AppMode) -> App {
    let mut app = App::new();

    match mode {
        AppMode::Full => {
            app.add_plugins(DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Dungeon And Idiots".to_string(),
                    resolution: (1440.0, 900.0).into(),
                    present_mode: bevy::window::PresentMode::AutoVsync,
                    ..default()
                }),
                ..default()
            }));
        }
        AppMode::Headless => {
            app.add_plugins(MinimalPlugins);
            init_headless_assets(&mut app);
        }
    }

    app.insert_resource(RuntimeMode {
        full: mode == AppMode::Full,
    })
    .init_state::<GameState>();
    configure_game_plugins(&mut app, mode, true);

    app
}

pub fn build_test_app(initial_state: GameState) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
        .insert_resource(RuntimeMode { full: false })
        .insert_state(initial_state)
        .insert_resource(save::default_profile());
    init_headless_assets(&mut app);
    configure_game_plugins(&mut app, AppMode::Headless, false);

    app
}

fn init_headless_assets(app: &mut App) {
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<SceneSpawner>();
}

fn configure_game_plugins(app: &mut App, mode: AppMode, include_save: bool) {
    app.insert_resource(ClearColor(Color::srgb(0.03, 0.04, 0.05)))
        .add_event::<save::ProfileDirty>()
        .add_plugins((
            physics::PhysicsPlugin {
                full: mode == AppMode::Full,
            },
            items::ItemsPlugin,
            inventory::InventoryPlugin,
            player_rig::PlayerRigPlugin {
                full: mode == AppMode::Full,
            },
            input::InputPlugin {
                enabled: mode == AppMode::Full,
            },
            dungeon::DungeonPlugin {
                full: mode == AppMode::Full,
            },
            combat::CombatPlugin,
            ai::AiPlugin,
        ));

    if include_save {
        app.add_plugins(save::SavePlugin);
    }

    if mode == AppMode::Full {
        app.add_plugins(ui::UiPlugin)
            .add_systems(Startup, grab_cursor_on_startup);
    }
}

fn grab_cursor_on_startup(mut primary_window: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = primary_window.get_single_mut() {
        window.cursor_options.visible = false;
        window.cursor_options.grab_mode = CursorGrabMode::Locked;
    }
}
