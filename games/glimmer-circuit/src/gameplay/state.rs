use super::entities::{Direction, Position};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    Title,
    Attract,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub mode: GameMode,
    pub stage: u8,
    pub wave: u8,
    pub elapsed_ticks: u32,
    pub score: u32,
    pub hearts: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub player_position: Position,
    pub player_heading: Direction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub mode: GameMode,
    pub stage: u8,
    pub wave: u8,
    pub elapsed_ticks: u32,
    pub score: u32,
    pub hearts: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub player_position: Position,
    pub player_heading: Direction,
    pub stage_seed: u32,
    pub wave_seed: u32,
}

impl GameState {
    pub fn new() -> Self {
        Self {
            mode: GameMode::Title,
            stage: 1,
            wave: 1,
            elapsed_ticks: 0,
            score: 0,
            hearts: 3,
            dew_lights: 0,
            gate_charge: 0,
            player_position: Position::default(),
            player_heading: Direction::East,
            stage_seed: 0,
            wave_seed: 0,
        }
    }

    pub fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            mode: self.mode,
            stage: self.stage,
            wave: self.wave,
            elapsed_ticks: self.elapsed_ticks,
            score: self.score,
            hearts: self.hearts,
            dew_lights: self.dew_lights,
            gate_charge: self.gate_charge,
            player_position: self.player_position,
            player_heading: self.player_heading,
        }
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}
