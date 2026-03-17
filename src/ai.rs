use avian3d::prelude::*;
use bevy::prelude::*;

use crate::app_state::GameState;
use crate::combat::{EnemyActor, PlayerVitals};
use crate::items::GameCatalog;
use crate::physics::{enemy_center, player_contact_filter};
use crate::player_rig::{Player, PlayerEntities};

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct EnemyMotorState {
    pub vertical_velocity: f32,
    pub grounded: bool,
}

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            enemy_attack_logic.run_if(in_state(GameState::DungeonRun)),
        );
    }
}

fn enemy_attack_logic(
    entities: Res<PlayerEntities>,
    catalog: Res<GameCatalog>,
    mut spatial_query: SpatialQuery,
    mut player_vitals: Query<&mut PlayerVitals, With<Player>>,
    mut enemy_query: Query<(Entity, &Transform, &mut EnemyActor)>,
) {
    let Some(player) = entities.player else {
        return;
    };
    let Ok(mut vitals) = player_vitals.get_mut(player) else {
        return;
    };

    spatial_query.update_pipeline();

    for (entity, transform, mut actor) in &mut enemy_query {
        actor.last_attack_tick += 1;

        let touches_player = !spatial_query
            .shape_intersections(
                &Collider::sphere(actor.attack_distance(&catalog)),
                enemy_center(transform.translation),
                Quat::IDENTITY,
                &player_contact_filter([entity]),
            )
            .is_empty();

        if touches_player
            && actor.last_attack_tick >= (actor.attack_cadence(&catalog) * 30.0) as u64
        {
            vitals.health -= actor.attack_damage(&catalog);
            actor.last_attack_tick = 0;
        }
    }
}
