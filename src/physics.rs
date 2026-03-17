use avian3d::math::AdjustPrecision;
use avian3d::prelude::*;
use bevy::prelude::*;

use crate::ai::EnemyMotorState;
use crate::app_state::GameState;
use crate::combat::EnemyActor;
use crate::input::ActiveRigInput;
use crate::items::GameCatalog;
use crate::player_rig::{Player, PlayerEntities};

const PLAYER_RADIUS: f32 = 0.35;
const PLAYER_CYLINDER: f32 = 1.0;
const PLAYER_CENTER_HEIGHT: f32 = PLAYER_RADIUS + PLAYER_CYLINDER * 0.5;
const ENEMY_RADIUS: f32 = 0.4;
const ENEMY_CYLINDER: f32 = 0.8;
const ENEMY_CENTER_HEIGHT: f32 = ENEMY_RADIUS + ENEMY_CYLINDER * 0.5;
const GRAVITY: f32 = 22.0;
const GROUND_SNAP: f32 = 0.15;
const MOVE_SKIN: f32 = 0.025;
const MAX_SLIDE_PASSES: usize = 3;

#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
pub enum GameLayer {
    #[default]
    Default,
    World,
    Player,
    Enemy,
    Sensor,
    Melee,
}

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CharacterMotor {
    pub vertical_velocity: f32,
    pub grounded: bool,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PlayerColliderProxy;

pub struct PhysicsPlugin {
    pub full: bool,
}

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default());

        if self.full && std::env::var("DUNGEON_DEBUG_PHYSICS").is_ok() {
            app.add_plugins(PhysicsDebugPlugin::default());
        }

        let physics_schedule = app
            .get_schedule_mut(PhysicsSchedule)
            .expect("physics schedule should exist after PhysicsPlugins");

        physics_schedule.add_systems(
            (
                apply_player_motor,
                apply_enemy_motor.after(apply_player_motor),
            )
                .chain()
                .in_set(PhysicsStepSet::First),
        );
    }
}

pub fn player_body_shape() -> Collider {
    Collider::capsule(PLAYER_RADIUS, PLAYER_CYLINDER)
}

pub fn enemy_body_shape() -> Collider {
    Collider::capsule(ENEMY_RADIUS, ENEMY_CYLINDER)
}

pub fn player_center(translation: Vec3) -> Vec3 {
    translation + Vec3::Y * PLAYER_CENTER_HEIGHT
}

pub fn enemy_center(translation: Vec3) -> Vec3 {
    translation + Vec3::Y * ENEMY_CENTER_HEIGHT
}

pub fn interaction_filter() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::Sensor])
}

pub fn world_motion_filter(
    excluded_entities: impl IntoIterator<Item = Entity>,
) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::World, GameLayer::Enemy])
        .with_excluded_entities(excluded_entities)
}

pub fn enemy_motion_filter(
    excluded_entities: impl IntoIterator<Item = Entity>,
) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::World, GameLayer::Enemy, GameLayer::Player])
        .with_excluded_entities(excluded_entities)
}

pub fn melee_filter(excluded_entities: impl IntoIterator<Item = Entity>) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::Enemy]).with_excluded_entities(excluded_entities)
}

pub fn player_contact_filter(
    excluded_entities: impl IntoIterator<Item = Entity>,
) -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::Player]).with_excluded_entities(excluded_entities)
}

pub fn sensor_layers() -> CollisionLayers {
    CollisionLayers::new(GameLayer::Sensor, [GameLayer::Player])
}

pub fn world_layers() -> CollisionLayers {
    CollisionLayers::new(GameLayer::World, [GameLayer::Player, GameLayer::Enemy])
}

pub fn player_layers() -> CollisionLayers {
    CollisionLayers::new(
        GameLayer::Player,
        [GameLayer::World, GameLayer::Enemy, GameLayer::Sensor],
    )
}

pub fn enemy_layers() -> CollisionLayers {
    CollisionLayers::new(
        GameLayer::Enemy,
        [GameLayer::World, GameLayer::Player, GameLayer::Enemy],
    )
}

fn apply_player_motor(
    state: Res<State<GameState>>,
    time: Res<Time<Physics>>,
    input: Res<ActiveRigInput>,
    entities: Res<PlayerEntities>,
    mut spatial_query: SpatialQuery,
    proxy_query: Query<Entity, With<PlayerColliderProxy>>,
    mut query: Query<(&mut Transform, &mut CharacterMotor), With<Player>>,
) {
    if !matches!(state.get(), GameState::Home | GameState::DungeonRun) {
        return;
    }

    let Some(player) = entities.player else {
        return;
    };
    let Ok((mut transform, mut motor)) = query.get_mut(player) else {
        return;
    };

    spatial_query.update_pipeline();

    let desired =
        compute_horizontal_move(&transform, input.frame.move_axis, 5.0) * time.delta_secs();
    let body_shape = player_body_shape();
    let excluded = proxy_query.iter().collect::<Vec<_>>();

    if motor.grounded && desired.length_squared() == 0.0 {
        motor.vertical_velocity = motor.vertical_velocity.min(0.0);
    } else {
        motor.vertical_velocity -= GRAVITY * time.delta_secs();
    }

    let mut displacement = desired + Vec3::Y * motor.vertical_velocity * time.delta_secs();
    let current_center = player_center(transform.translation);
    let new_center = sweep_and_slide(
        &body_shape,
        current_center,
        &mut displacement,
        &spatial_query,
        &world_motion_filter(excluded),
    );

    transform.translation = new_center - Vec3::Y * PLAYER_CENTER_HEIGHT;

    motor.grounded = is_grounded(
        &body_shape,
        player_center(transform.translation),
        &spatial_query,
        &world_motion_filter(proxy_query.iter().collect::<Vec<_>>()),
    );
    if motor.grounded && motor.vertical_velocity < 0.0 {
        motor.vertical_velocity = 0.0;
    }
}

fn apply_enemy_motor(
    state: Res<State<GameState>>,
    time: Res<Time<Physics>>,
    entities: Res<PlayerEntities>,
    catalog: Res<GameCatalog>,
    mut spatial_query: SpatialQuery,
    mut query: Query<(Entity, &mut Transform, &EnemyActor, &mut EnemyMotorState), Without<Player>>,
    proxy_query: Query<Entity, With<PlayerColliderProxy>>,
    player_query: Query<&Transform, With<Player>>,
) {
    if *state.get() != GameState::DungeonRun {
        return;
    }

    let Some(player) = entities.player else {
        return;
    };
    let Ok(player_transform) = player_query.get(player) else {
        return;
    };

    spatial_query.update_pipeline();
    let player_pos = player_center(player_transform.translation);
    let player_proxy = proxy_query.iter().collect::<Vec<_>>();

    for (entity, mut transform, actor, mut motor) in &mut query {
        let target = player_pos - enemy_center(transform.translation);
        let planar_target = Vec3::new(target.x, 0.0, target.z);
        let distance = planar_target.length();
        let desired = if distance > actor.attack_distance(&catalog) * 0.85 {
            planar_target.normalize_or_zero() * actor.move_speed(&catalog) * time.delta_secs()
        } else {
            Vec3::ZERO
        };

        motor.vertical_velocity -= GRAVITY * time.delta_secs();
        let mut displacement = desired + Vec3::Y * motor.vertical_velocity * time.delta_secs();
        let mut excluded = vec![entity];
        excluded.extend(player_proxy.iter().copied());
        let new_center = sweep_and_slide(
            &enemy_body_shape(),
            enemy_center(transform.translation),
            &mut displacement,
            &spatial_query,
            &enemy_motion_filter(excluded),
        );

        transform.translation = new_center - Vec3::Y * ENEMY_CENTER_HEIGHT;
        motor.grounded = is_grounded(
            &enemy_body_shape(),
            enemy_center(transform.translation),
            &spatial_query,
            &enemy_motion_filter([entity]),
        );
        if motor.grounded && motor.vertical_velocity < 0.0 {
            motor.vertical_velocity = 0.0;
        }

        let look = player_transform.translation - transform.translation;
        let look_flat = Vec3::new(look.x, 0.0, look.z);
        if look_flat.length_squared() > 0.001 {
            let translation = transform.translation;
            transform.look_at(translation + look_flat, Vec3::Y);
        }
    }
}

fn compute_horizontal_move(transform: &Transform, axis: Vec2, speed: f32) -> Vec3 {
    let forward = transform.forward();
    let right = transform.right();
    let horizontal = forward * axis.y + right * axis.x;
    horizontal.clamp_length_max(1.0) * speed
}

pub fn is_grounded(
    shape: &Collider,
    center: Vec3,
    spatial_query: &SpatialQuery,
    filter: &SpatialQueryFilter,
) -> bool {
    spatial_query
        .cast_shape(
            shape,
            center,
            Quat::IDENTITY,
            Dir3::NEG_Y,
            &ShapeCastConfig::from_max_distance(GROUND_SNAP),
            filter,
        )
        .is_some()
}

pub fn sweep_and_slide(
    shape: &Collider,
    origin: Vec3,
    displacement: &mut Vec3,
    spatial_query: &SpatialQuery,
    filter: &SpatialQueryFilter,
) -> Vec3 {
    let mut position = origin;
    let mut remaining = *displacement;

    for _ in 0..MAX_SLIDE_PASSES {
        let distance = remaining.length();
        if distance <= f32::EPSILON {
            break;
        }

        let Ok(direction) = Dir3::new(remaining / distance) else {
            break;
        };

        let Some(hit) = spatial_query.cast_shape(
            shape,
            position,
            Quat::IDENTITY,
            direction,
            &ShapeCastConfig::from_max_distance(distance + MOVE_SKIN),
            filter,
        ) else {
            position += remaining;
            remaining = Vec3::ZERO;
            break;
        };

        let travel = (hit.distance - MOVE_SKIN).max(0.0);
        if travel > 0.0 {
            position += direction.adjust_precision() * travel;
        }

        let leftover = remaining - direction.adjust_precision() * travel;
        remaining = slide_against_normal(leftover, hit.normal1.adjust_precision());
    }

    position + remaining
}

pub fn slide_against_normal(vector: Vec3, normal: Vec3) -> Vec3 {
    let projected = vector - normal * vector.dot(normal);
    if projected.length_squared() < 1e-5 {
        Vec3::ZERO
    } else {
        projected
    }
}

pub fn sensor_intersections(
    spatial_query: &mut SpatialQuery,
    root_translation: Vec3,
    excluded_entities: impl IntoIterator<Item = Entity>,
) -> Vec<Entity> {
    spatial_query.update_pipeline();
    spatial_query.shape_intersections(
        &player_body_shape(),
        player_center(root_translation),
        Quat::IDENTITY,
        &interaction_filter().with_excluded_entities(excluded_entities),
    )
}

pub fn player_overlaps_collider(
    root_translation: Vec3,
    collider: &Collider,
    collider_translation: Vec3,
    collider_rotation: Quat,
) -> bool {
    contact_query::intersection_test(
        &player_body_shape(),
        player_center(root_translation),
        Quat::IDENTITY,
        collider,
        collider_translation,
        collider_rotation,
    )
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_projects_vector_off_normal() {
        let moved = slide_against_normal(Vec3::new(1.0, -1.0, 0.0), Vec3::Y);
        assert_eq!(moved, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn collision_layers_match_expected_contacts() {
        assert!(player_layers().interacts_with(world_layers()));
        assert!(enemy_layers().interacts_with(player_layers()));
        assert!(!sensor_layers().interacts_with(world_layers()));
    }
}
