pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
mod cartridge {
    use crate::gameplay::{GameState, InputFrame, rules, save};

    struct MeteorDrift {
        state: GameState,
    }

    impl ferripak::Game for MeteorDrift {
        const STATE_CAPACITY: usize = save::SAVE_SIZE;

        fn start() -> Self {
            raylib::InitWindow();
            Self {
                state: GameState::default(),
            }
        }

        fn update(&mut self) {
            let snapshot = rules::step(&mut self.state, InputFrame::default());
            let _frame = crate::visuals::scene::build(&snapshot);
        }

        fn reset(&mut self) -> bool {
            self.state = GameState::default();
            true
        }

        fn save_state(&self) -> Option<Vec<u8>> {
            Some(save::encode(&self.state).to_vec())
        }

        fn load_state(&mut self, data: &[u8]) -> bool {
            let Some(state) = save::decode(data) else {
                return false;
            };
            self.state = state;
            true
        }
    }

    ferripak::game!(MeteorDrift);
}
