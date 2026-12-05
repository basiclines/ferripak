pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
use gameplay::{GameState, rules, rules::InputFrame};

#[cfg(target_arch = "wasm32")]
struct HopperCrossing {
    state: GameState,
}

#[cfg(target_arch = "wasm32")]
impl ferripak::Game for HopperCrossing {
    fn start() -> Self {
        raylib::InitWindow();
        Self {
            state: GameState::new(),
        }
    }

    fn update(&mut self) {
        let events = rules::step(&mut self.state, InputFrame::default());
        let snapshot = self.state.snapshot();
        let _frame = visuals::scene::build_frame(&snapshot, visuals::QualityTier::Low);
        let _cues = fx_audio::synth::cues(&events);
    }

    fn reset(&mut self) -> bool {
        self.state = GameState::new();
        true
    }
}

#[cfg(target_arch = "wasm32")]
ferripak::game!(HopperCrossing);
