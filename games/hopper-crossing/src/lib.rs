pub mod fx_audio;
pub mod gameplay;
pub mod input;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
use ferripak::{Quality, button};
#[cfg(target_arch = "wasm32")]
use gameplay::{GameState, rules};
#[cfg(target_arch = "wasm32")]
use input::{InputBridge, RetroPadState};

#[cfg(target_arch = "wasm32")]
struct HopperCrossing {
    state: GameState,
    input: InputBridge,
    quality: visuals::QualityTier,
    last_core_quality: Option<Quality>,
}

#[cfg(target_arch = "wasm32")]
impl ferripak::Game for HopperCrossing {
    fn start() -> Self {
        raylib::InitWindow();
        ferripak::set_button_label(0, button::SELECT, "Cycle FX Quality");
        let core_quality = ferripak::quality();
        Self {
            state: GameState::new(),
            input: InputBridge::default(),
            quality: quality_tier(core_quality),
            last_core_quality: core_quality,
        }
    }

    fn update(&mut self) {
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = quality_tier(core_quality);
            self.last_core_quality = core_quality;
        }

        let sampled = self.input.sample(RetroPadState {
            buttons: ferripak::buttons(0),
            left_stick: ferripak::stick_left(0),
        });
        if sampled.select_pressed {
            self.quality = next_quality(self.quality);
        }

        let events = rules::step(&mut self.state, sampled.frame);
        if events
            .iter()
            .any(|event| event.kind == gameplay::GameEventKind::Hop)
        {
            if let Some(direction) = sampled.frame.hop {
                self.input.record_hop(direction);
            }
        }
        let snapshot = self.state.snapshot();
        let _frame = visuals::scene::build_frame(&snapshot, self.quality);
        let _cues = fx_audio::synth::cues(&events);
    }

    fn reset(&mut self) -> bool {
        self.state = GameState::new();
        true
    }
}

#[cfg(target_arch = "wasm32")]
fn quality_tier(quality: Option<Quality>) -> visuals::QualityTier {
    match quality {
        Some(Quality::Low) => visuals::QualityTier::Low,
        Some(Quality::Medium) => visuals::QualityTier::Medium,
        Some(Quality::Ultra) => visuals::QualityTier::Ultra,
        Some(Quality::High) | None => visuals::QualityTier::High,
    }
}

#[cfg(target_arch = "wasm32")]
fn next_quality(quality: visuals::QualityTier) -> visuals::QualityTier {
    match quality {
        visuals::QualityTier::Low => visuals::QualityTier::Medium,
        visuals::QualityTier::Medium => visuals::QualityTier::High,
        visuals::QualityTier::High => visuals::QualityTier::Ultra,
        visuals::QualityTier::Ultra => visuals::QualityTier::Low,
    }
}

#[cfg(target_arch = "wasm32")]
ferripak::game!(HopperCrossing);
