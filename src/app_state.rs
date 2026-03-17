use bevy::prelude::*;

#[derive(States, Default, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum GameState {
    #[default]
    Boot,
    Home,
    DungeonRun,
    RunSummary,
    GameOverTransition,
}
