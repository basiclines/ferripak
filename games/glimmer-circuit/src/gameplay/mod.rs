pub mod bot;
pub mod entities;
pub mod input;
pub mod physics;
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
        let input = if self.state.run.mode == GameMode::Attract && input == InputFrame::default() {
            bot::next_input(&self.state)
        } else {
            input
        };
        let events = rules::step(&mut self.state, input);
        GameplayFrame {
            snapshot: self.state.snapshot(),
            events,
        }
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut GameState {
        &mut self.state
    }

    pub fn save_state(&self) -> [u8; save::SAVE_SIZE] {
        save::encode_state(&self.state)
    }

    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), save::SaveError> {
        save::load_state(&mut self.state, bytes)
    }

    pub fn start_attract(&mut self) {
        self.state = GameState::new();
        self.state.run.mode = GameMode::Attract;
    }
}

impl Default for Gameplay {
    fn default() -> Self {
        Self::new()
    }
}
