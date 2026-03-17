use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

use crate::app_state::GameState;

pub trait RigPoseSource {
    fn sample(&self) -> RigInputFrame;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RigInputFrame {
    pub move_axis: Vec2,
    pub look_delta: Vec2,
    pub left_swing: bool,
    pub right_swing: bool,
    pub interact: bool,
    pub toggle_inventory: bool,
    pub inventory_up: bool,
    pub inventory_down: bool,
    pub slot_prev: bool,
    pub slot_next: bool,
    pub equip_selected: bool,
    pub stash_selected: bool,
}

#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ActiveRigInput {
    pub frame: RigInputFrame,
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct DesktopRigInputProvider {
    pub look_sensitivity: f32,
}

impl Default for DesktopRigInputProvider {
    fn default() -> Self {
        Self {
            look_sensitivity: 0.003,
        }
    }
}

impl RigPoseSource for DesktopRigInputProvider {
    fn sample(&self) -> RigInputFrame {
        let _ = self;
        RigInputFrame::default()
    }
}

pub struct InputPlugin {
    pub enabled: bool,
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveRigInput>();
        if self.enabled {
            app.init_resource::<DesktopRigInputProvider>().add_systems(
                Update,
                capture_desktop_input.run_if(
                    in_state(GameState::Home)
                        .or(in_state(GameState::DungeonRun))
                        .or(in_state(GameState::RunSummary))
                        .or(in_state(GameState::GameOverTransition)),
                ),
            );
        }
    }
}

fn capture_desktop_input(
    mut mouse_motion: EventReader<MouseMotion>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    provider: Res<DesktopRigInputProvider>,
    mut active_input: ResMut<ActiveRigInput>,
) {
    let mut look_delta = Vec2::ZERO;
    for event in mouse_motion.read() {
        look_delta += event.delta;
    }

    let move_axis = Vec2::new(
        axis(&keyboard, KeyCode::KeyD, KeyCode::KeyA),
        axis(&keyboard, KeyCode::KeyW, KeyCode::KeyS),
    );

    active_input.frame = RigInputFrame {
        move_axis: move_axis.clamp_length_max(1.0),
        look_delta: look_delta * provider.look_sensitivity,
        left_swing: mouse_buttons.just_pressed(MouseButton::Left),
        right_swing: mouse_buttons.just_pressed(MouseButton::Right),
        interact: keyboard.just_pressed(KeyCode::KeyF),
        toggle_inventory: keyboard.just_pressed(KeyCode::Tab),
        inventory_up: keyboard.just_pressed(KeyCode::ArrowUp),
        inventory_down: keyboard.just_pressed(KeyCode::ArrowDown),
        slot_prev: keyboard.just_pressed(KeyCode::ArrowLeft),
        slot_next: keyboard.just_pressed(KeyCode::ArrowRight),
        equip_selected: keyboard.just_pressed(KeyCode::Enter),
        stash_selected: keyboard.just_pressed(KeyCode::Backspace),
    };
}

fn axis(input: &ButtonInput<KeyCode>, positive: KeyCode, negative: KeyCode) -> f32 {
    let mut value = 0.0;
    if input.pressed(positive) {
        value += 1.0;
    }
    if input.pressed(negative) {
        value -= 1.0;
    }
    value
}
