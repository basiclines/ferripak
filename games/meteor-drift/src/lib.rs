pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
mod cartridge {
    use crate::gameplay::{GameState, InputFrame, rules, save};

    struct MeteorDrift {
        state: GameState,
        audio: crate::fx_audio::synth::FxAudio,
        visuals: crate::visuals::scene::Renderer,
    }

    impl ferripak::Game for MeteorDrift {
        const STATE_CAPACITY: usize = save::SAVE_SIZE;

        fn start() -> Self {
            raylib::InitWindow();
            Self {
                state: GameState::default(),
                audio: crate::fx_audio::synth::FxAudio::default(),
                visuals: crate::visuals::scene::Renderer::new(),
            }
        }

        fn update(&mut self) {
            let snapshot = rules::step(&mut self.state, InputFrame::default());
            self.audio.update(&snapshot);
            self.visuals.draw(&snapshot);
        }

        fn reset(&mut self) -> bool {
            self.state = GameState::default();
            self.audio = crate::fx_audio::synth::FxAudio::default();
            self.visuals.reset();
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
            self.audio = crate::fx_audio::synth::FxAudio::default();
            self.visuals.reset();
            true
        }
    }

    ferripak::game!(MeteorDrift);
}
