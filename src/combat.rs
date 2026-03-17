use avian3d::prelude::*;
use bevy::prelude::*;

use crate::app_state::GameState;
use crate::dungeon::{CurrentRun, DungeonSceneEntity, LootPickup, SessionIds, handle_player_death};
use crate::input::ActiveRigInput;
use crate::inventory::LastInventoryMessage;
use crate::items::{GameCatalog, ItemInstance, StorageSlotKind};
use crate::physics::{enemy_body_shape, enemy_center, sensor_layers};
use crate::player_rig::{Hand, HandSide, Player, PlayerEntities};
use crate::save::{ProfileDirty, ProfileSave};

#[derive(Debug, Clone, Copy, Component)]
pub struct PlayerVitals {
    pub health: f32,
    pub max_health: f32,
}

impl Default for PlayerVitals {
    fn default() -> Self {
        Self {
            health: 100.0,
            max_health: 100.0,
        }
    }
}

#[derive(Debug, Clone, Component)]
pub struct EnemyActor {
    pub def_id: String,
    pub last_attack_tick: u64,
}

impl EnemyActor {
    pub fn move_speed(&self, catalog: &GameCatalog) -> f32 {
        catalog.enemy(&self.def_id).speed
    }

    pub fn attack_damage(&self, catalog: &GameCatalog) -> f32 {
        catalog.enemy(&self.def_id).attack_damage
    }

    pub fn attack_cadence(&self, catalog: &GameCatalog) -> f32 {
        catalog.enemy(&self.def_id).attack_cadence
    }

    pub fn attack_distance(&self, catalog: &GameCatalog) -> f32 {
        catalog.enemy(&self.def_id).attack_range
    }
}

#[derive(Debug, Clone, Copy, Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn for_enemy(def_id: &str) -> Self {
        let (current, max) = match def_id {
            "skeleton" => (32.0, 32.0),
            "crawler" => (24.0, 24.0),
            "warden" => (56.0, 56.0),
            _ => (20.0, 20.0),
        };
        Self { current, max }
    }
}

#[derive(Debug, Clone, Copy, Component, Default)]
pub struct SwingState {
    pub id: u64,
    pub timer: u8,
}

#[derive(Debug, Clone, Copy, Component, Default)]
pub struct LastSwingHit {
    pub swing_id: u64,
}

#[derive(Debug, Clone, Copy, Component)]
pub struct EnemyColliderOwner {
    pub enemy: Entity,
}

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CombatClock {
    pub swing_counter: u64,
    pub tick: u64,
}

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CombatClock>().add_systems(
            Update,
            (
                begin_swings.run_if(in_state(GameState::DungeonRun)),
                resolve_swings.run_if(in_state(GameState::DungeonRun)),
                tick_swing_timers.run_if(in_state(GameState::DungeonRun)),
                cleanup_dead_enemies.run_if(in_state(GameState::DungeonRun)),
                process_player_death.run_if(in_state(GameState::DungeonRun)),
            ),
        );
    }
}

fn begin_swings(
    input: Res<ActiveRigInput>,
    mut clock: ResMut<CombatClock>,
    current_run: Res<CurrentRun>,
    mut query: Query<(&Hand, &mut SwingState)>,
) {
    let Some(run) = current_run.0.as_ref() else {
        return;
    };

    for (hand, mut swing) in &mut query {
        let wants_swing = match hand.side {
            HandSide::Left => {
                input.frame.left_swing && run.active_loadout.get(StorageSlotKind::OffHand).is_some()
            }
            HandSide::Right => {
                input.frame.right_swing
                    && run.active_loadout.get(StorageSlotKind::MainHand).is_some()
            }
        };

        if wants_swing {
            clock.swing_counter += 1;
            swing.id = clock.swing_counter;
            swing.timer = 10;
        }
    }
}

fn resolve_swings(
    mut enemy_query: Query<(Entity, &Transform, &mut Health, &mut LastSwingHit), With<EnemyActor>>,
    hand_query: Query<(&Hand, &Transform, &SwingState)>,
    player_query: Query<&Transform, With<Player>>,
    entities: Res<PlayerEntities>,
    current_run: Res<CurrentRun>,
    catalog: Res<GameCatalog>,
    mut last_message: ResMut<LastInventoryMessage>,
) {
    let Some(run) = current_run.0.as_ref() else {
        return;
    };
    let Some(player) = entities.player else {
        return;
    };
    let Ok(player_transform) = player_query.get(player) else {
        return;
    };
    for (hand, hand_transform, swing) in &hand_query {
        if swing.timer == 0 {
            continue;
        }

        let weapon_slot = match hand.side {
            HandSide::Left => StorageSlotKind::OffHand,
            HandSide::Right => StorageSlotKind::MainHand,
        };
        let Some(item) = run.active_loadout.get(weapon_slot) else {
            continue;
        };
        let Some(stats) = catalog.item(&item.def_id).combat else {
            continue;
        };

        let hand_world =
            player_transform.translation + player_transform.rotation * hand_transform.translation;
        let weapon_volume = Collider::sphere(stats.reach * 0.5);

        for (_entity, enemy_transform, mut health, mut last_hit) in &mut enemy_query {
            if last_hit.swing_id == swing.id {
                continue;
            }

            let enemy_hit = contact_query::intersection_test(
                &weapon_volume,
                hand_world,
                Quat::IDENTITY,
                &enemy_body_shape(),
                enemy_center(enemy_transform.translation),
                Quat::IDENTITY,
            )
            .unwrap_or(false);

            if enemy_hit {
                health.current -= stats.damage;
                last_hit.swing_id = swing.id;
                last_message.0 = format!("Hit for {:.0} damage", stats.damage);
            }
        }
    }
}

fn tick_swing_timers(mut clock: ResMut<CombatClock>, mut query: Query<&mut SwingState>) {
    clock.tick += 1;
    for mut swing in &mut query {
        swing.timer = swing.timer.saturating_sub(1);
    }
}

fn cleanup_dead_enemies(
    mut commands: Commands,
    query: Query<(Entity, &Transform, &EnemyActor, &Health), With<EnemyActor>>,
    mut session_ids: ResMut<SessionIds>,
) {
    for (entity, transform, enemy, health) in &query {
        if health.current > 0.0 {
            continue;
        }

        let drop_def = match enemy.def_id.as_str() {
            "skeleton" => "bone_dagger",
            "crawler" => "charred_idol",
            "warden" => "grave_axe",
            _ => "charred_idol",
        };

        commands.spawn((
            DungeonSceneEntity,
            LootPickup {
                item: ItemInstance {
                    instance_id: session_ids.next_item_id,
                    def_id: drop_def.to_string(),
                },
            },
            RigidBody::Static,
            Sensor,
            Collider::sphere(0.65),
            CollisionLayers::new(sensor_layers().memberships, sensor_layers().filters),
            Transform::from_translation(transform.translation + Vec3::new(0.5, 0.0, 0.0)),
            GlobalTransform::default(),
            Name::new("DroppedLoot"),
        ));
        session_ids.next_item_id += 1;
        commands.entity(entity).despawn_recursive();
    }
}

fn process_player_death(
    mut current_run: ResMut<CurrentRun>,
    mut profile: ResMut<ProfileSave>,
    mut player_query: Query<&mut PlayerVitals, With<Player>>,
    entities: Res<PlayerEntities>,
    mut next_state: ResMut<NextState<GameState>>,
    mut dirty_writer: EventWriter<ProfileDirty>,
    mut last_message: ResMut<LastInventoryMessage>,
) {
    let Some(player) = entities.player else {
        return;
    };
    let Ok(mut vitals) = player_query.get_mut(player) else {
        return;
    };

    if vitals.health > 0.0 {
        return;
    }

    handle_player_death(&mut current_run, &mut profile, &mut last_message);
    vitals.health = vitals.max_health;
    dirty_writer.send(ProfileDirty);
    next_state.set(GameState::GameOverTransition);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_health_factory_matches_known_values() {
        assert_eq!(Health::for_enemy("warden").max, 56.0);
        assert_eq!(Health::for_enemy("crawler").current, 24.0);
    }
}
