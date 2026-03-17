use avian3d::prelude::Position;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use dungeon_and_idiots::app_state::GameState;
use dungeon_and_idiots::build_test_app;
use dungeon_and_idiots::combat::PlayerVitals;
use dungeon_and_idiots::dungeon::{CurrentRun, ExtractionPad, StartGate};
use dungeon_and_idiots::input::{ActiveRigInput, RigInputFrame};
use dungeon_and_idiots::items::{GameCatalog, StorageSlotKind};
use dungeon_and_idiots::physics::player_overlaps_collider;
use dungeon_and_idiots::player_rig::PlayerEntities;
use dungeon_and_idiots::save::ProfileSave;

fn clear_input(app: &mut App) {
    app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame::default();
}

fn interact_once(app: &mut App) {
    app.world_mut()
        .resource_mut::<ActiveRigInput>()
        .frame
        .interact = true;
    app.update();
    clear_input(app);
    app.update();
}

#[test]
fn home_gate_sensor_detects_player_overlap() {
    let mut app = build_test_app(GameState::Home);
    app.update();

    let player = app.world().resource::<PlayerEntities>().player.unwrap();
    let gate_position = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Transform, With<StartGate>>();
        query.single(world).translation
    };
    app.world_mut().entity_mut(player).insert((
        Transform::from_translation(Vec3::new(gate_position.x, 0.0, gate_position.z)),
        Position::from_xyz(gate_position.x, 0.0, gate_position.z),
    ));
    app.update();

    let player_translation = app.world().get::<Transform>(player).unwrap().translation;
    let mut system_state: SystemState<
        Query<(&Transform, &avian3d::prelude::Collider), With<StartGate>>,
    > = SystemState::new(app.world_mut());
    let gate_query = system_state.get(app.world());
    assert!(gate_query.iter().any(|(transform, collider)| {
        player_overlaps_collider(
            player_translation,
            collider,
            transform.translation,
            transform.rotation,
        )
    }));
}

#[test]
fn extraction_keeps_active_loadout_and_returns_home() {
    let mut app = build_test_app(GameState::DungeonRun);
    {
        let catalog = app.world().resource::<GameCatalog>().clone();
        let mut profile = app.world_mut().resource_mut::<ProfileSave>();
        let sword = profile.stash.remove(0);
        profile
            .home_loadout
            .insert_exact(StorageSlotKind::MainHand, sword, &catalog)
            .expect("starter sword should equip");
    }

    app.update();

    let player = app.world().resource::<PlayerEntities>().player.unwrap();
    app.update();
    let extraction_position = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Transform, With<ExtractionPad>>();
        query.single(world).translation
    };
    app.world_mut().entity_mut(player).insert((
        Transform::from_translation(Vec3::new(extraction_position.x, 0.0, extraction_position.z)),
        Position::from_xyz(extraction_position.x, 0.0, extraction_position.z),
    ));
    app.update();

    interact_once(&mut app);
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::RunSummary
    );

    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Home
    );
    assert!(app.world().resource::<CurrentRun>().0.is_none());
    assert!(
        app.world()
            .resource::<ProfileSave>()
            .home_loadout
            .get(StorageSlotKind::MainHand)
            .is_some()
    );
}

#[test]
fn death_clears_active_loadout_but_not_stash() {
    let mut app = build_test_app(GameState::DungeonRun);
    {
        let catalog = app.world().resource::<GameCatalog>().clone();
        let mut profile = app.world_mut().resource_mut::<ProfileSave>();
        let sword = profile.stash.remove(0);
        profile
            .home_loadout
            .insert_exact(StorageSlotKind::MainHand, sword, &catalog)
            .expect("starter sword should equip");
    }

    app.update();

    let player = app.world().resource::<PlayerEntities>().player.unwrap();
    app.world_mut().entity_mut(player).insert(PlayerVitals {
        health: 0.0,
        max_health: 100.0,
    });

    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::GameOverTransition
    );

    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Home
    );
    let profile = app.world().resource::<ProfileSave>();
    assert!(profile.home_loadout.items().is_empty());
    assert!(!profile.stash.is_empty());
    assert!(profile.deaths >= 1);
}
