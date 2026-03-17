use avian3d::prelude::Position;
use bevy::prelude::*;
use dungeon_and_idiots::app_state::GameState;
use dungeon_and_idiots::build_test_app;
use dungeon_and_idiots::input::{ActiveRigInput, RigInputFrame};
use dungeon_and_idiots::player_rig::PlayerEntities;

#[test]
fn player_stays_on_floor_and_does_not_clip_through_home_wall() {
    let mut app = build_test_app(GameState::Home);
    app.update();

    let player = app.world().resource::<PlayerEntities>().player.unwrap();
    app.world_mut().entity_mut(player).insert((
        Transform::from_translation(Vec3::new(-13.0, 0.0, 0.0)),
        Position::from_xyz(-13.0, 0.0, 0.0),
    ));

    for _ in 0..45 {
        app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame {
            move_axis: Vec2::new(-1.0, 0.0),
            ..default()
        };
        app.update();
    }

    app.world_mut().resource_mut::<ActiveRigInput>().frame = RigInputFrame::default();
    app.update();

    let transform = *app.world().get::<Transform>(player).unwrap();
    assert!(
        transform.translation.x > -14.25,
        "player moved through the home wall: {:?}",
        transform.translation
    );
    assert!(
        transform.translation.y >= -0.05,
        "player fell below the home floor: {:?}",
        transform.translation
    );
}
