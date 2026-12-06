pub mod fx_audio;
pub mod gameplay;
pub mod input;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
use ferripak::{CameraMode as CoreCameraMode, Quality, button};
#[cfg(target_arch = "wasm32")]
use gameplay::{AttractDriver, GameMode, GameState, rules, save};
#[cfg(target_arch = "wasm32")]
use input::{InputBridge, RetroPadState};

#[cfg(target_arch = "wasm32")]
struct HopperCrossing {
    state: GameState,
    input: InputBridge,
    bot: AttractDriver,
    quality: visuals::QualityTier,
    last_core_quality: Option<Quality>,
    audio: fx_audio::synth::FxAudio,
    camera: fx_audio::camera::CameraRig,
    renderer: visuals::Renderer,
}

#[cfg(target_arch = "wasm32")]
impl HopperCrossing {
    fn persistent_best_score() -> u32 {
        let mut bytes = [0; save::PERSISTENT_SIZE];
        let length = ferripak::save::read(&mut bytes);
        save::PersistentRecord::decode(&bytes[..length]).map_or(0, |record| record.best_score)
    }

    fn persist_best_score(&self) {
        let record = save::PersistentRecord {
            best_score: self.state.best_score,
            wave: u16::from(self.state.run.wave),
        };
        ferripak::save::write(&record.encode());
    }
}

#[cfg(target_arch = "wasm32")]
impl ferripak::Game for HopperCrossing {
    const STATE_CAPACITY: usize = save::STATE_CAPACITY;

    fn start() -> Self {
        raylib::InitWindow();
        ferripak::set_button_label(0, button::A, "Start / Rewind");
        ferripak::set_button_label(0, button::B, "Brake");
        ferripak::set_button_label(0, button::START, "Pause / Resume");
        ferripak::set_button_label(0, button::L, "Hop Left");
        ferripak::set_button_label(0, button::R, "Hop Right");
        ferripak::set_button_label(0, button::X, "Toggle Camera");
        ferripak::set_button_label(0, button::SELECT, "Cycle FX Quality");
        let core_quality = ferripak::quality();
        let mut state = GameState::new_title();
        state.best_score = Self::persistent_best_score();
        Self {
            state,
            input: InputBridge::default(),
            bot: AttractDriver::new(),
            quality: quality_tier(core_quality),
            last_core_quality: core_quality,
            audio: fx_audio::synth::FxAudio::default(),
            camera: fx_audio::camera::CameraRig::default(),
            renderer: visuals::Renderer::new(),
        }
    }

    fn update(&mut self) {
        let mut quality_changed = false;
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = quality_tier(core_quality);
            self.last_core_quality = core_quality;
            quality_changed = true;
        }
        let buttons = ferripak::buttons(0);
        let sampled = self.input.sample(RetroPadState {
            buttons,
            left_stick: ferripak::stick_left(0),
        });
        if sampled.select_pressed {
            let next = next_quality(self.quality);
            quality_changed |= next != self.quality;
            self.quality = next;
        }

        let frame = if self.state.mode == GameMode::Attract {
            self.bot.intent(&self.state.snapshot())
        } else {
            sampled.frame
        };
        let previous_best = self.state.best_score;
        let events =
            rules::step_with_camera_toggle(&mut self.state, frame, sampled.camera_toggle_pressed);
        self.state.best_score = self.state.best_score.max(self.state.score);
        if self.state.best_score > previous_best {
            self.persist_best_score();
        }
        if events
            .iter()
            .any(|event| event.kind == gameplay::GameEventKind::Hop)
        {
            if let Some(direction) = frame.hop {
                self.input.record_hop(direction);
            }
        }
        let snapshot = self.state.snapshot();
        let frame = visuals::scene::build_frame(&snapshot, self.quality);
        let camera_frame = self
            .camera
            .update(camera_mode(ferripak::camera_mode()), &snapshot);
        self.renderer.draw(
            &frame,
            visuals::CameraPresentation {
                offset: camera_frame.offset,
                bank: camera_frame.bank,
                wide: camera_frame.wide,
            },
        );
        self.audio.update(&events, quality_changed);
    }

    fn reset(&mut self) -> bool {
        let best_score = self.state.best_score;
        self.state = GameState::new_title();
        self.state.best_score = best_score;
        self.input = InputBridge::default();
        self.audio = fx_audio::synth::FxAudio::default();
        self.camera = fx_audio::camera::CameraRig::default();
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(save::save_state(&self.state).to_vec())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        if save::load_state(&mut self.state, data).is_err() {
            return false;
        }
        self.input = InputBridge::default();
        self.audio = fx_audio::synth::FxAudio::default();
        self.camera = fx_audio::camera::CameraRig::default();
        true
    }
}

#[cfg(target_arch = "wasm32")]
fn camera_mode(mode: Option<CoreCameraMode>) -> Option<fx_audio::camera::CameraMode> {
    mode.map(|mode| match mode {
        CoreCameraMode::Chase => fx_audio::camera::CameraMode::DynamicChase,
        CoreCameraMode::Wide => fx_audio::camera::CameraMode::ArcadeOverhead,
    })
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
