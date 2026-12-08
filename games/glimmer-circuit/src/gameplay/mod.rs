pub mod bot;
pub mod entities;
pub mod rules;
pub mod save;
pub mod stages;
pub mod state;

pub use entities::{Direction, Position};
pub use rules::{GameEvent, GameEventKind, InputFrame};
pub use state::{GameMode, GameSnapshot, GameState};

pub struct GameplayFrame {
    pub snapshot: GameSnapshot,
    pub events: Vec<GameEvent>,
}

pub struct Gameplay {
    state: GameState,
}

impl Gameplay {
    pub fn new() -> Self {
        Self {
            state: GameState::new(),
        }
    }

    pub fn tick(&mut self, input: InputFrame) -> GameplayFrame {
        let events = rules::step(&mut self.state, input);
        GameplayFrame {
            snapshot: self.state.snapshot(),
            events,
        }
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
