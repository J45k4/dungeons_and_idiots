use avian3d::prelude::*;
use bevy::math::primitives::Cuboid;
use bevy::prelude::*;
use rand::prelude::*;
use serde::{Deserialize, Serialize};

use crate::RuntimeMode;
use crate::ai::EnemyMotorState;
use crate::app_state::GameState;
use crate::combat::{EnemyActor, EnemyColliderOwner, Health, LastSwingHit, PlayerVitals};
use crate::input::ActiveRigInput;
use crate::inventory::{InventoryPanel, LastInventoryMessage, Loadout, selected_slot};
use crate::items::{ACTIVE_SLOT_ORDER, GameCatalog, ItemInstance, RoomTemplate};
use crate::physics::{
    enemy_body_shape, enemy_layers, player_overlaps_collider, sensor_layers, world_layers,
};
use crate::player_rig::{Player, PlayerEntities};
use crate::save::{ProfileDirty, ProfileSave};

const HOME_START: Vec3 = Vec3::new(0.0, 0.0, 10.0);
const HOME_STASH: Vec3 = Vec3::new(-4.0, 0.0, 0.0);
const HOME_GATE: Vec3 = Vec3::new(0.0, 0.0, -12.0);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunState {
    pub seed: u64,
    pub current_floor: u32,
    pub active_loadout: Loadout,
}

#[derive(Resource, Debug, Default, Clone)]
pub struct CurrentRun(pub Option<RunState>);

#[derive(Resource, Debug, Default, Clone)]
pub struct RunBanner(pub String);

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct SessionIds {
    pub next_item_id: u64,
    pub next_seed: u64,
}

#[derive(Resource, Debug, Default)]
pub struct PendingSummaryTimer(pub u8);

#[derive(Resource, Debug, Default)]
pub struct PendingFloorRespawn(pub bool);

#[derive(Component)]
pub struct HomeSceneEntity;

#[derive(Component)]
pub struct DungeonSceneEntity;

#[derive(Component)]
pub struct StartGate;

#[derive(Component)]
pub struct StashPedestal;

#[derive(Component)]
pub struct ExtractionPad;

#[derive(Component)]
pub struct StairsDown;

#[derive(Component, Debug, Clone)]
pub struct LootPickup {
    pub item: ItemInstance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedRoom {
    pub template_id: &'static str,
    pub center: Vec3,
    pub width: f32,
    pub depth: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedFloor {
    pub floor_index: u32,
    pub rooms: Vec<GeneratedRoom>,
    pub connections: Vec<(usize, usize)>,
    pub start_position: Vec3,
    pub extraction_position: Vec3,
    pub stairs_position: Vec3,
    pub enemy_spawns: Vec<(Vec3, &'static str)>,
    pub loot_spawns: Vec<(Vec3, &'static str)>,
}

pub struct DungeonPlugin {
    pub full: bool,
}

impl Plugin for DungeonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentRun>()
            .init_resource::<RunBanner>()
            .init_resource::<SessionIds>()
            .init_resource::<PendingSummaryTimer>()
            .init_resource::<PendingFloorRespawn>()
            .add_systems(OnEnter(GameState::Home), setup_home)
            .add_systems(OnExit(GameState::Home), cleanup_home)
            .add_systems(OnEnter(GameState::DungeonRun), setup_dungeon)
            .add_systems(OnExit(GameState::DungeonRun), cleanup_dungeon)
            .add_systems(
                Update,
                (
                    sync_session_ids_from_profile.run_if(in_state(GameState::Home)),
                    handle_home_input.run_if(in_state(GameState::Home)),
                    handle_dungeon_input.run_if(in_state(GameState::DungeonRun)),
                    apply_pending_floor_respawn.run_if(in_state(GameState::DungeonRun)),
                    tick_summary_state.run_if(in_state(GameState::RunSummary)),
                    tick_game_over_state.run_if(in_state(GameState::GameOverTransition)),
                ),
            );
    }
}

fn sync_session_ids_from_profile(mut session_ids: ResMut<SessionIds>, profile: Res<ProfileSave>) {
    if session_ids.next_item_id != 0 {
        return;
    }

    let max_id = profile
        .stash
        .iter()
        .chain(profile.home_loadout.items().iter())
        .map(|item| item.instance_id)
        .max()
        .unwrap_or(0);

    session_ids.next_item_id = max_id + 1;
    session_ids.next_seed = 1;
}

fn setup_home(
    mut commands: Commands,
    runtime_mode: Res<RuntimeMode>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    entities: Res<PlayerEntities>,
    mut player_query: Query<&mut Transform, With<Player>>,
    mut vitals_query: Query<&mut PlayerVitals, With<Player>>,
) {
    if let Some(player) = entities.player {
        if let Ok(mut transform) = player_query.get_mut(player) {
            transform.translation = HOME_START;
            transform.rotation = Quat::IDENTITY;
        }
        if let Ok(mut vitals) = vitals_query.get_mut(player) {
            vitals.health = vitals.max_health;
        }
    }

    spawn_static_box(
        &mut commands,
        HomeSceneEntity,
        Vec3::new(0.0, -0.1, 0.0),
        Vec3::new(32.0, 0.2, 32.0),
        runtime_mode.full,
        &mut meshes.as_deref_mut(),
        &mut materials.as_deref_mut(),
        Color::srgb(0.18, 0.17, 0.15),
        "HomeFloor",
    );

    for (position, scale) in [
        (Vec3::new(-15.5, 1.5, 0.0), Vec3::new(1.0, 1.0, 11.0)),
        (Vec3::new(15.5, 1.5, 0.0), Vec3::new(1.0, 1.0, 11.0)),
        (Vec3::new(0.0, 1.5, 15.5), Vec3::new(10.6, 1.0, 1.0)),
        (Vec3::new(-6.0, 1.5, -15.5), Vec3::new(6.0, 1.0, 1.0)),
        (Vec3::new(6.0, 1.5, -15.5), Vec3::new(6.0, 1.0, 1.0)),
    ] {
        spawn_static_box(
            &mut commands,
            HomeSceneEntity,
            position,
            scale * 3.0,
            runtime_mode.full,
            &mut meshes.as_deref_mut(),
            &mut materials.as_deref_mut(),
            Color::srgb(0.35, 0.3, 0.25),
            "HomeWall",
        );
    }

    spawn_sensor_box(
        &mut commands,
        HomeSceneEntity,
        StartGate,
        HOME_GATE + Vec3::new(0.0, 1.2, 0.0),
        Vec3::new(4.0, 3.0, 2.0),
        "HomeGate",
    );
    spawn_sensor_box(
        &mut commands,
        HomeSceneEntity,
        StashPedestal,
        HOME_STASH + Vec3::new(0.0, 1.1, 0.0),
        Vec3::new(3.0, 2.5, 3.0),
        "StashSensor",
    );

    if runtime_mode.full {
        let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut())
        else {
            return;
        };
        commands.spawn((
            HomeSceneEntity,
            Mesh3d(meshes.add(Mesh::from(Cuboid::new(2.2, 2.4, 2.2)))),
            MeshMaterial3d(materials.add(Color::srgb(0.12, 0.4, 0.7))),
            Transform::from_translation(HOME_STASH + Vec3::Y * 1.2),
            GlobalTransform::default(),
            Name::new("StashVisual"),
        ));

        commands.spawn((
            HomeSceneEntity,
            Mesh3d(meshes.add(Mesh::from(Cuboid::new(4.0, 4.0, 1.0)))),
            MeshMaterial3d(materials.add(Color::srgb(0.12, 0.7, 0.35))),
            Transform::from_translation(HOME_GATE + Vec3::new(0.0, 2.0, 0.0)),
            GlobalTransform::default(),
            Name::new("GateVisual"),
        ));
    }
}

fn cleanup_home(mut commands: Commands, query: Query<Entity, With<HomeSceneEntity>>) {
    for entity in &query {
        commands.entity(entity).despawn_recursive();
    }
}

fn setup_dungeon(
    mut commands: Commands,
    runtime_mode: Res<RuntimeMode>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut current_run: ResMut<CurrentRun>,
    profile: Res<ProfileSave>,
    catalog: Res<GameCatalog>,
    mut session_ids: ResMut<SessionIds>,
    entities: Res<PlayerEntities>,
    mut player_query: Query<&mut Transform, With<Player>>,
) {
    if current_run.0.is_none() {
        let seed = session_ids.next_seed.max(1);
        session_ids.next_seed += 1;
        current_run.0 = Some(RunState {
            seed,
            current_floor: 1,
            active_loadout: profile.home_loadout.clone(),
        });
    }

    let run = current_run.0.clone().expect("run should exist");
    let floor = generate_floor(run.seed, run.current_floor, &catalog.rooms);
    spawn_floor(
        &mut commands,
        floor,
        runtime_mode.full,
        meshes.as_deref_mut(),
        materials.as_deref_mut(),
    );

    if let Some(player) = entities.player {
        if let Ok(mut transform) = player_query.get_mut(player) {
            transform.translation = Vec3::new(0.0, 0.0, 6.0);
            transform.rotation = Quat::IDENTITY;
        }
    }
}

fn cleanup_dungeon(mut commands: Commands, query: Query<Entity, With<DungeonSceneEntity>>) {
    for entity in &query {
        commands.entity(entity).despawn_recursive();
    }
}

fn handle_home_input(
    input: Res<ActiveRigInput>,
    mut inventory_panel: ResMut<InventoryPanel>,
    mut profile: ResMut<ProfileSave>,
    catalog: Res<GameCatalog>,
    mut last_message: ResMut<LastInventoryMessage>,
    mut dirty_writer: EventWriter<ProfileDirty>,
    entities: Res<PlayerEntities>,
    player_query: Query<&Transform, With<Player>>,
    gate_query: Query<(&Transform, &Collider), With<StartGate>>,
    stash_query: Query<(&Transform, &Collider), With<StashPedestal>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(player) = entities.player else {
        return;
    };
    let Ok(player_transform) = player_query.get(player) else {
        return;
    };
    let touching_gate = gate_query.iter().any(|(transform, collider)| {
        player_overlaps_collider(
            player_transform.translation,
            collider,
            transform.translation,
            transform.rotation,
        )
    });
    let touching_stash = stash_query.iter().any(|(transform, collider)| {
        player_overlaps_collider(
            player_transform.translation,
            collider,
            transform.translation,
            transform.rotation,
        )
    });

    if inventory_panel.visible {
        if !touching_stash {
            inventory_panel.visible = false;
            last_message.0 = "Move to the stash pedestal to manage gear".to_string();
            return;
        }
        if input.frame.inventory_up {
            inventory_panel.selected_stash_index =
                inventory_panel.selected_stash_index.saturating_sub(1);
        }
        if input.frame.inventory_down && !profile.stash.is_empty() {
            inventory_panel.selected_stash_index = (inventory_panel.selected_stash_index + 1)
                .min(profile.stash.len().saturating_sub(1));
        }
        if input.frame.slot_prev {
            inventory_panel.selected_slot_index =
                inventory_panel.selected_slot_index.saturating_sub(1);
        }
        if input.frame.slot_next {
            inventory_panel.selected_slot_index =
                (inventory_panel.selected_slot_index + 1) % ACTIVE_SLOT_ORDER.len();
        }
        if input.frame.equip_selected && inventory_panel.selected_stash_index < profile.stash.len()
        {
            let slot = selected_slot(&inventory_panel);
            let item = profile.stash[inventory_panel.selected_stash_index].clone();
            match profile.home_loadout.insert_exact(slot, item, &catalog) {
                Ok(replaced) => {
                    let _ = profile.stash.remove(inventory_panel.selected_stash_index);
                    if let Some(item) = replaced {
                        profile.stash.push(item);
                    }
                    last_message.0 = format!("Equipped {:?}", slot);
                    dirty_writer.send(ProfileDirty);
                }
                Err(error) => {
                    last_message.0 = error;
                }
            }
        }
        if input.frame.stash_selected {
            let slot = selected_slot(&inventory_panel);
            if let Some(item) = profile.home_loadout.remove(slot) {
                profile.stash.push(item);
                last_message.0 = format!("Moved {:?} item to stash", slot);
                dirty_writer.send(ProfileDirty);
            }
        }
    }

    if input.frame.toggle_inventory && !touching_stash && !inventory_panel.visible {
        last_message.0 = "Stand at the stash to manage equipment".to_string();
    }

    if input.frame.interact && touching_gate {
        next_state.set(GameState::DungeonRun);
        last_message.0 = "Started a dungeon run".to_string();
    } else if input.frame.toggle_inventory && touching_stash {
        inventory_panel.visible = !inventory_panel.visible;
    }
}

fn handle_dungeon_input(
    mut commands: Commands,
    input: Res<ActiveRigInput>,
    catalog: Res<GameCatalog>,
    entities: Res<PlayerEntities>,
    player_query: Query<&Transform, With<Player>>,
    extraction_query: Query<(&Transform, &Collider), With<ExtractionPad>>,
    stairs_query: Query<(&Transform, &Collider), With<StairsDown>>,
    loot_query: Query<(Entity, &LootPickup, &Transform, &Collider)>,
    mut current_run: ResMut<CurrentRun>,
    mut profile: ResMut<ProfileSave>,
    mut session_ids: ResMut<SessionIds>,
    mut next_state: ResMut<NextState<GameState>>,
    mut last_message: ResMut<LastInventoryMessage>,
    mut dirty_writer: EventWriter<ProfileDirty>,
    mut pending_floor_respawn: ResMut<PendingFloorRespawn>,
) {
    let Some(player) = entities.player else {
        return;
    };
    let Ok(player_transform) = player_query.get(player) else {
        return;
    };
    let player_position = player_transform.translation;

    if input.frame.interact {
        for (entity, pickup, transform, collider) in &loot_query {
            if player_overlaps_collider(
                player_position,
                collider,
                transform.translation,
                transform.rotation,
            ) {
                let run = current_run.0.as_mut().expect("run should exist");
                match run
                    .active_loadout
                    .add_to_first_free_slot(pickup.item.clone(), &catalog)
                {
                    Ok(slot) => {
                        commands.entity(entity).despawn_recursive();
                        last_message.0 = format!("Picked up loot into {:?}", slot);
                    }
                    Err(_) => {
                        last_message.0 = "No free body slot for loot".to_string();
                    }
                }
                return;
            }
        }
    }

    if input.frame.interact
        && extraction_query.iter().any(|(transform, collider)| {
            player_overlaps_collider(
                player_position,
                collider,
                transform.translation,
                transform.rotation,
            )
        })
    {
        if let Some(run) = current_run.0.take() {
            profile.home_loadout = run.active_loadout;
            profile.runs_completed += 1;
            profile.successful_extractions += 1;
            last_message.0 = format!("Extracted from floor {}", run.current_floor);
            dirty_writer.send(ProfileDirty);
            next_state.set(GameState::RunSummary);
        }
        return;
    }

    if input.frame.interact
        && stairs_query.iter().any(|(transform, collider)| {
            player_overlaps_collider(
                player_position,
                collider,
                transform.translation,
                transform.rotation,
            )
        })
    {
        if let Some(run) = current_run.0.as_mut() {
            run.current_floor += 1;
            pending_floor_respawn.0 = true;
            last_message.0 = format!("Descended to floor {}", run.current_floor);
            session_ids.next_seed = session_ids.next_seed.max(run.seed + 1);
        }
    }
}

fn apply_pending_floor_respawn(
    mut commands: Commands,
    mut pending_floor_respawn: ResMut<PendingFloorRespawn>,
    current_run: Res<CurrentRun>,
    catalog: Res<GameCatalog>,
    runtime_mode: Res<RuntimeMode>,
    dungeon_entities: Query<Entity, With<DungeonSceneEntity>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    entities: Res<PlayerEntities>,
    mut player_query: Query<&mut Transform, With<Player>>,
) {
    if !pending_floor_respawn.0 {
        return;
    }
    let Some(run) = current_run.0.as_ref() else {
        pending_floor_respawn.0 = false;
        return;
    };

    for entity in &dungeon_entities {
        commands.entity(entity).despawn_recursive();
    }

    let floor = generate_floor(run.seed, run.current_floor, &catalog.rooms);
    spawn_floor(
        &mut commands,
        floor,
        runtime_mode.full,
        meshes.as_deref_mut(),
        materials.as_deref_mut(),
    );

    if let Some(player) = entities.player {
        if let Ok(mut player_transform) = player_query.get_mut(player) {
            player_transform.translation = Vec3::new(0.0, 0.0, 6.0);
            player_transform.rotation = Quat::IDENTITY;
        }
    }

    pending_floor_respawn.0 = false;
}

fn tick_summary_state(
    runtime_mode: Res<RuntimeMode>,
    mut countdown: ResMut<PendingSummaryTimer>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    countdown.0 = countdown.0.saturating_add(1);
    if runtime_mode.full {
        if countdown.0 >= 60 {
            countdown.0 = 0;
            next_state.set(GameState::Home);
        }
    } else {
        countdown.0 = 0;
        next_state.set(GameState::Home);
    }
}

fn tick_game_over_state(
    runtime_mode: Res<RuntimeMode>,
    mut countdown: ResMut<PendingSummaryTimer>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    countdown.0 = countdown.0.saturating_add(1);
    if runtime_mode.full {
        if countdown.0 >= 45 {
            countdown.0 = 0;
            next_state.set(GameState::Home);
        }
    } else {
        countdown.0 = 0;
        next_state.set(GameState::Home);
    }
}

fn spawn_floor(
    commands: &mut Commands,
    floor: GeneratedFloor,
    full: bool,
    mut meshes: Option<&mut Assets<Mesh>>,
    mut materials: Option<&mut Assets<StandardMaterial>>,
) {
    let GeneratedFloor {
        floor_index,
        rooms,
        extraction_position,
        stairs_position,
        enemy_spawns,
        loot_spawns,
        ..
    } = floor;

    for room in rooms {
        spawn_room_geometry(
            commands,
            room.center,
            room.width,
            room.depth,
            full,
            &mut meshes,
            &mut materials,
            floor_index,
            room.template_id,
        );
    }

    spawn_sensor_box(
        commands,
        DungeonSceneEntity,
        ExtractionPad,
        extraction_position + Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(3.0, 2.0, 3.0),
        "ExtractionPad",
    );
    spawn_sensor_box(
        commands,
        DungeonSceneEntity,
        StairsDown,
        stairs_position + Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(3.0, 2.0, 3.0),
        "StairsDown",
    );

    for (position, enemy_id) in enemy_spawns {
        let enemy = commands
            .spawn((
                DungeonSceneEntity,
                EnemyActor {
                    def_id: enemy_id.to_string(),
                    last_attack_tick: 0,
                },
                EnemyMotorState::default(),
                RigidBody::Kinematic,
                Health::for_enemy(enemy_id),
                LastSwingHit::default(),
                Transform::from_translation(position),
                GlobalTransform::default(),
                Name::new(format!("Enemy_{enemy_id}")),
            ))
            .id();

        let collider = commands
            .spawn((
                DungeonSceneEntity,
                EnemyColliderOwner { enemy },
                enemy_body_shape(),
                CollisionLayers::new(enemy_layers().memberships, enemy_layers().filters),
                Transform::from_xyz(0.0, 0.8, 0.0),
                GlobalTransform::default(),
                Name::new(format!("EnemyCollider_{enemy_id}")),
            ))
            .id();
        commands.entity(enemy).add_child(collider);
    }

    let mut item_id = 5_000;
    for (position, def_id) in loot_spawns {
        commands.spawn((
            DungeonSceneEntity,
            LootPickup {
                item: ItemInstance {
                    instance_id: item_id,
                    def_id: def_id.to_string(),
                },
            },
            RigidBody::Static,
            Sensor,
            Collider::from(Cuboid::new(1.0, 1.0, 1.0)),
            CollisionLayers::new(sensor_layers().memberships, sensor_layers().filters),
            Transform::from_translation(position + Vec3::Y * 0.5),
            GlobalTransform::default(),
            Name::new(format!("Loot_{def_id}")),
        ));
        item_id += 1;
    }
}

pub fn generate_floor(seed: u64, depth: u32, templates: &[RoomTemplate]) -> GeneratedFloor {
    let mut rng = StdRng::seed_from_u64(seed ^ ((depth as u64) << 12));
    let mut rooms = Vec::new();
    let mut connections = Vec::new();
    let mut z_cursor = 0.0;
    let room_count = 4 + (depth.min(3) as usize);

    for room_index in 0..room_count {
        let template = if room_index == 0 {
            templates
                .iter()
                .find(|room| room.tags.contains(&"entry"))
                .expect("entry hall should exist")
        } else {
            let candidates: Vec<_> = templates
                .iter()
                .filter(|room| depth >= room.min_depth && depth <= room.max_depth)
                .collect();
            candidates[rng.gen_range(0..candidates.len())]
        };

        let lateral = if room_index == 0 {
            0.0
        } else {
            rng.gen_range(-3.0..3.0)
        };
        let center = Vec3::new(lateral, 0.0, z_cursor);
        rooms.push(GeneratedRoom {
            template_id: template.id,
            center,
            width: template.width,
            depth: template.depth,
        });
        if room_index > 0 {
            connections.push((room_index - 1, room_index));
        }
        z_cursor -= template.depth * 0.82;
    }

    let extraction_position = rooms[1.min(rooms.len() - 1)].center + Vec3::new(2.0, 0.0, -2.0);
    let stairs_position = rooms.last().expect("last room").center + Vec3::new(-2.5, 0.0, -2.5);

    let mut enemy_spawns = Vec::new();
    let enemy_cycle = ["skeleton", "crawler", "warden"];
    for (room_index, room) in rooms.iter().enumerate().skip(1) {
        let enemy_id = enemy_cycle[(room_index + depth as usize) % enemy_cycle.len()];
        enemy_spawns.push((room.center + Vec3::new(0.0, 0.0, -1.5), enemy_id));
        if room_index % 2 == 0 {
            enemy_spawns.push((room.center + Vec3::new(1.8, 0.0, 1.6), "crawler"));
        }
    }

    let loot_cycle = ["bone_dagger", "charred_idol", "grave_axe", "miner_helm"];
    let loot_spawns = rooms
        .iter()
        .enumerate()
        .skip(1)
        .take(2)
        .map(|(index, room)| {
            (
                room.center + Vec3::new(-1.5, 0.0, 1.2),
                loot_cycle[(index + depth as usize) % loot_cycle.len()],
            )
        })
        .collect();

    GeneratedFloor {
        floor_index: depth,
        rooms,
        connections,
        start_position: Vec3::new(0.0, 0.0, 6.0),
        extraction_position,
        stairs_position,
        enemy_spawns,
        loot_spawns,
    }
}

fn spawn_room_geometry(
    commands: &mut Commands,
    center: Vec3,
    width: f32,
    depth: f32,
    full: bool,
    meshes: &mut Option<&mut Assets<Mesh>>,
    materials: &mut Option<&mut Assets<StandardMaterial>>,
    floor_index: u32,
    template_id: &str,
) {
    spawn_static_box(
        commands,
        DungeonSceneEntity,
        center + Vec3::new(0.0, -0.1, 0.0),
        Vec3::new(width, 0.2, depth),
        full,
        meshes,
        materials,
        Color::srgb(0.11, 0.11, 0.12),
        &format!("RoomFloor_{floor_index}_{template_id}"),
    );

    let wall_color = Color::srgb(0.19, 0.18, 0.2);
    let wall_height = 3.0;
    let wall_thickness = 0.6;
    let gap_width = 4.0;
    let half_w = width * 0.5;
    let half_d = depth * 0.5;
    let side_segment = ((width - gap_width) * 0.5).max(1.5);

    for (offset, size) in [
        (
            Vec3::new(-half_w, wall_height * 0.5, 0.0),
            Vec3::new(wall_thickness, wall_height, depth),
        ),
        (
            Vec3::new(half_w, wall_height * 0.5, 0.0),
            Vec3::new(wall_thickness, wall_height, depth),
        ),
        (
            Vec3::new(
                -(gap_width * 0.5 + side_segment * 0.5),
                wall_height * 0.5,
                -half_d,
            ),
            Vec3::new(side_segment, wall_height, wall_thickness),
        ),
        (
            Vec3::new(
                gap_width * 0.5 + side_segment * 0.5,
                wall_height * 0.5,
                -half_d,
            ),
            Vec3::new(side_segment, wall_height, wall_thickness),
        ),
        (
            Vec3::new(
                -(gap_width * 0.5 + side_segment * 0.5),
                wall_height * 0.5,
                half_d,
            ),
            Vec3::new(side_segment, wall_height, wall_thickness),
        ),
        (
            Vec3::new(
                gap_width * 0.5 + side_segment * 0.5,
                wall_height * 0.5,
                half_d,
            ),
            Vec3::new(side_segment, wall_height, wall_thickness),
        ),
    ] {
        spawn_static_box(
            commands,
            DungeonSceneEntity,
            center + offset,
            size,
            full,
            meshes,
            materials,
            wall_color,
            "RoomWall",
        );
    }
}

fn spawn_static_box<M: Component>(
    commands: &mut Commands,
    scene_marker: M,
    center: Vec3,
    size: Vec3,
    full: bool,
    meshes: &mut Option<&mut Assets<Mesh>>,
    materials: &mut Option<&mut Assets<StandardMaterial>>,
    color: Color,
    name: &str,
) {
    let mut entity = commands.spawn((
        scene_marker,
        RigidBody::Static,
        Collider::from(Cuboid::new(size.x, size.y, size.z)),
        CollisionLayers::new(world_layers().memberships, world_layers().filters),
        Transform::from_translation(center),
        GlobalTransform::default(),
        Name::new(name.to_string()),
    ));

    if full {
        if let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut()) {
            entity.insert((
                Mesh3d(meshes.add(Mesh::from(Cuboid::new(size.x, size.y, size.z)))),
                MeshMaterial3d(materials.add(color)),
            ));
        }
    }
}

fn spawn_sensor_box<M1: Component, M2: Component>(
    commands: &mut Commands,
    scene_marker: M1,
    sensor_marker: M2,
    center: Vec3,
    size: Vec3,
    name: &str,
) {
    commands.spawn((
        scene_marker,
        sensor_marker,
        RigidBody::Static,
        Sensor,
        Collider::from(Cuboid::new(size.x, size.y, size.z)),
        CollisionLayers::new(sensor_layers().memberships, sensor_layers().filters),
        Transform::from_translation(center),
        GlobalTransform::default(),
        Name::new(name.to_string()),
    ));
}

pub fn handle_player_death(
    current_run: &mut CurrentRun,
    profile: &mut ProfileSave,
    last_message: &mut LastInventoryMessage,
) {
    if current_run.0.take().is_some() {
        profile.home_loadout.clear();
        profile.deaths += 1;
        profile.runs_completed += 1;
        last_message.0 = "You died and lost your active gear".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::GameCatalog;

    #[test]
    fn generated_floor_has_linear_connectivity() {
        let catalog = GameCatalog::default();
        let floor = generate_floor(11, 2, &catalog.rooms);

        assert!(floor.rooms.len() >= 4);
        assert_eq!(floor.connections.len(), floor.rooms.len() - 1);
        assert_ne!(floor.extraction_position, floor.stairs_position);
    }
}
