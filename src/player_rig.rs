use avian3d::prelude::*;
use bevy::prelude::*;

use crate::app_state::GameState;
use crate::combat::{PlayerVitals, SwingState};
use crate::input::ActiveRigInput;
use crate::physics::{CharacterMotor, PlayerColliderProxy, player_body_shape, player_layers};

const PLAYER_HEIGHT: f32 = 1.72;
const TURN_SPEED: f32 = 2.6;

#[derive(Debug, Clone, Copy, Component)]
pub struct Player;

#[derive(Debug, Clone, Copy, Component)]
pub struct Head;

#[derive(Debug, Clone, Copy, Component, Eq, PartialEq)]
pub enum HandSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Component)]
pub struct Hand {
    pub side: HandSide,
}

#[derive(Debug, Clone, Copy, Component)]
pub struct BodyAnchor;

#[derive(Debug, Clone, Copy, Component)]
pub struct Grounded;

#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct PlayerEntities {
    pub player: Option<Entity>,
    pub head: Option<Entity>,
    pub left_hand: Option<Entity>,
    pub right_hand: Option<Entity>,
}

pub struct PlayerRigPlugin {
    pub full: bool,
}

impl Plugin for PlayerRigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerEntities>();

        if self.full {
            app.add_systems(Startup, (spawn_player_rig, spawn_camera_and_light).chain());
        } else {
            app.add_systems(Startup, spawn_player_rig);
        }

        app.add_systems(
            Update,
            apply_desktop_rig_input
                .run_if(in_state(GameState::Home).or(in_state(GameState::DungeonRun))),
        );
    }
}

fn spawn_player_rig(mut commands: Commands, mut entities: ResMut<PlayerEntities>) {
    let player = commands
        .spawn((
            Player,
            Grounded,
            Transform::from_xyz(0.0, 0.0, 0.0),
            Visibility::default(),
            RigidBody::Kinematic,
            CharacterMotor::default(),
            PlayerVitals::default(),
            Name::new("PlayerRoot"),
        ))
        .id();

    let head = commands
        .spawn((
            Head,
            Transform::from_xyz(0.0, PLAYER_HEIGHT, 0.0),
            Visibility::default(),
            Name::new("Head"),
        ))
        .id();

    let left_hand = commands
        .spawn((
            Hand {
                side: HandSide::Left,
            },
            SwingState::default(),
            Transform::from_xyz(-0.35, 1.25, -0.25),
            Visibility::default(),
            Name::new("LeftHand"),
        ))
        .id();

    let right_hand = commands
        .spawn((
            Hand {
                side: HandSide::Right,
            },
            SwingState::default(),
            Transform::from_xyz(0.35, 1.25, -0.25),
            Visibility::default(),
            Name::new("RightHand"),
        ))
        .id();

    let collider = commands
        .spawn((
            PlayerColliderProxy,
            player_body_shape(),
            Transform::from_xyz(0.0, 0.85, 0.0),
            CollisionLayers::new(player_layers().memberships, player_layers().filters),
            Name::new("PlayerCollider"),
        ))
        .id();

    commands
        .entity(player)
        .add_children(&[head, left_hand, right_hand, collider]);

    entities.player = Some(player);
    entities.head = Some(head);
    entities.left_hand = Some(left_hand);
    entities.right_hand = Some(right_hand);
}

fn spawn_camera_and_light(mut commands: Commands, entities: Res<PlayerEntities>) {
    let Some(head) = entities.head else {
        return;
    };

    commands.entity(head).with_children(|parent| {
        parent.spawn((
            Camera3d::default(),
            Transform::default(),
            GlobalTransform::default(),
            Name::new("PlayerCamera"),
        ));
        parent.spawn((
            PointLight {
                intensity: 1_800.0,
                shadows_enabled: true,
                range: 30.0,
                ..default()
            },
            Transform::from_xyz(0.0, 0.5, 0.2),
            GlobalTransform::default(),
            Name::new("LanternLight"),
        ));
    });
}

fn apply_desktop_rig_input(
    input: Res<ActiveRigInput>,
    entities: Res<PlayerEntities>,
    mut player_query: Query<&mut Transform, With<Player>>,
    mut hand_query: Query<(&Hand, &mut Transform), Without<Player>>,
) {
    let Some(player_entity) = entities.player else {
        return;
    };

    let Ok(mut player_transform) = player_query.get_mut(player_entity) else {
        return;
    };

    player_transform.rotate_y(-input.frame.look_delta.x * TURN_SPEED);

    for (hand, mut transform) in &mut hand_query {
        let swing = match hand.side {
            HandSide::Left => input.frame.left_swing,
            HandSide::Right => input.frame.right_swing,
        };

        let base = match hand.side {
            HandSide::Left => Vec3::new(-0.35, 1.25, -0.25),
            HandSide::Right => Vec3::new(0.35, 1.25, -0.25),
        };

        transform.translation = if swing {
            base + Vec3::new(0.0, 0.15, -0.75)
        } else {
            base
        };
    }
}
