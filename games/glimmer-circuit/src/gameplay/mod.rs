pub mod bot;
pub mod entities;
pub mod rules;
pub mod save;
pub mod stages;
pub mod state;

pub use entities::{Direction, Position};
pub use rules::{GameEvent, GameEventKind, InputFrame};
pub use state::{GameMode, GameSnapshot, GameState};

pub struct Gameplay {
    state: GameState,
}

impl Gameplay {
    pub fn new() -> Self {
        Self {
            state: GameState::new(),
        }
    }

    pub fn tick(&mut self) -> GameSnapshot {
        rules::step(&mut self.state, InputFrame::default());
        self.state.snapshot()
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }
}

impl Default for Gameplay {
    fn default() -> Self {
        Self::new()
    }
}
