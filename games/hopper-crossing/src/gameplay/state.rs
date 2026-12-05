use super::entities::{Courier, GridPosition};

pub const HISTORY_TICKS: usize = 120;
pub const STAGE_TICKS: u32 = 4_500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    Title,
    #[default]
    Playing,
    Paused,
    Attract,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub tick: u32,
    pub mode: GameMode,
    pub courier: Courier,
    pub score: u32,
    pub stage_ticks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub tick: u32,
    pub mode: GameMode,
    pub courier: Courier,
    pub score: u32,
    pub stage_ticks: u32,
}

impl GameState {
    pub const fn new() -> Self {
        Self {
            tick: 0,
            mode: GameMode::Playing,
            courier: Courier::new(GridPosition::new(0, 0)),
            score: 0,
            stage_ticks: 0,
        }
    }

    pub const fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            tick: self.tick,
            mode: self.mode,
            courier: self.courier,
            score: self.score,
            stage_ticks: self.stage_ticks,
        }
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}
