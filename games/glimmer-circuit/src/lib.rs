pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
mod cartridge {
    use super::{fx_audio::FxAudio, gameplay::Gameplay, visuals::Visuals};
    use ferripak::Game;
    use ferripak::button::SELECT;
    use raylib::InitWindow;

    struct GlimmerCircuit {
        gameplay: Gameplay,
        visuals: Visuals,
        fx_audio: FxAudio,
    }

    impl Game for GlimmerCircuit {
        fn start() -> Self {
            InitWindow();
            ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
            Self {
                gameplay: Gameplay::new(),
                visuals: Visuals::new(),
                fx_audio: FxAudio::new(),
            }
        }

        fn update(&mut self) {
            let frame = self.gameplay.tick(Default::default());
            self.visuals.draw(&frame.snapshot);
            self.fx_audio.update(&frame.events);
        }
    }

    ferripak::game!(GlimmerCircuit);
}
