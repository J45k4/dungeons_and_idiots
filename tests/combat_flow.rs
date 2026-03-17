use avian3d::prelude::Position;
use bevy::prelude::*;
use dungeon_and_idiots::app_state::GameState;
use dungeon_and_idiots::build_test_app;
use dungeon_and_idiots::combat::{EnemyActor, Health};
use dungeon_and_idiots::input::{ActiveRigInput, RigInputFrame};
use dungeon_and_idiots::items::{GameCatalog, StorageSlotKind};
use dungeon_and_idiots::player_rig::PlayerEntities;
use dungeon_and_idiots::save::ProfileSave;

#[test]
fn weapon_swing_damages_and_can_kill_enemy() {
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
    let enemy_entity = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<EnemyActor>>();
        query
            .iter(world)
            .next()
            .expect("expected at least one enemy")
    };
    let enemy_position = app
        .world()
        .get::<Transform>(enemy_entity)
        .unwrap()
        .translation;
    app.world_mut().entity_mut(player).insert((
        Transform::from_translation(enemy_position + Vec3::new(0.0, 0.0, 1.2)),
        Position::from(enemy_position + Vec3::new(0.0, 0.0, 1.2)),
    ));
    app.update();

    let initial_health = app.world().get::<Health>(enemy_entity).unwrap().current;
    let mut damaged_health = initial_health;
    for _ in 0..3 {
        app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame {
            right_swing: true,
            ..default()
        };
        app.update();
        damaged_health = app.world().get::<Health>(enemy_entity).unwrap().current;
        if damaged_health < initial_health {
            break;
        }
        app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame::default();
        app.update();
    }
    assert!(damaged_health < initial_health);

    for _ in 0..4 {
        app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame {
            right_swing: true,
            ..default()
        };
        app.update();
        app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame::default();
        app.update();
    }

    assert!(app.world().get_entity(enemy_entity).is_err());
}
