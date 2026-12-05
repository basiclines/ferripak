pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
struct StarfallBastion {
    snapshot: gameplay::GameSnapshot,
    attract: gameplay::bot::AttractDemo,
    events: gameplay::GameEvents,
    visuals: visuals::Visuals,
    audio: fx_audio::synth::FxAudio,
    quality: visuals::QualityTier,
    last_core_quality: Option<ferripak::Quality>,
    held_buttons: u16,
}

#[cfg(target_arch = "wasm32")]
impl ferripak::Game for StarfallBastion {
    const STATE_CAPACITY: usize = gameplay::save::SAVE_STATE_SIZE;

    fn start() -> Self {
        raylib::InitWindow();
        ferripak::set_button_label(0, ferripak::button::SELECT, "Cycle FX Quality");
        let last_core_quality = ferripak::quality();
        let snapshot = gameplay::GameSnapshot::default();
        Self {
            snapshot,
            attract: gameplay::bot::AttractDemo::new(),
            events: gameplay::GameEvents::default(),
            visuals: visuals::Visuals::new(),
            audio: fx_audio::synth::FxAudio::new(),
            quality: last_core_quality.map_or(visuals::QualityTier::High, quality_tier),
            last_core_quality,
            held_buttons: ferripak::buttons(0),
        }
    }

    fn update(&mut self) {
        let buttons = ferripak::buttons(0);
        let pressed = buttons & !self.held_buttons;
        let core_quality = ferripak::quality();
        let mut ui_changed = false;
        if core_quality != self.last_core_quality {
            self.last_core_quality = core_quality;
            if let Some(core_quality) = core_quality {
                self.quality = quality_tier(core_quality);
                ui_changed = true;
            }
        } else if pressed & ferripak::button::SELECT != 0 {
            self.quality = self.quality.next();
            ui_changed = true;
        }
        self.held_buttons = buttons;

        let digital_x = (buttons & ferripak::button::RIGHT != 0) as i32 as f32
            - (buttons & ferripak::button::LEFT != 0) as i32 as f32;
        let (stick_x, _) = ferripak::stick_left(0);
        let move_x = (digital_x + ferripak::apply_deadzone(stick_x, 0.18)).clamp(-1.0, 1.0);
        let previous_snapshot = self.snapshot;
        gameplay::advance_into(
            &mut self.snapshot,
            gameplay::InputFrame {
                move_x: (move_x * 127.0).round() as i8,
                fire: buttons & ferripak::button::A != 0,
                phase_toggle: pressed & ferripak::button::B != 0,
                select_void: pressed & ferripak::button::L != 0,
                select_solar: pressed & ferripak::button::R != 0,
                beam: pressed & ferripak::button::Y != 0,
                start: pressed & ferripak::button::START != 0,
                confirm: pressed & ferripak::button::A != 0,
            },
            &mut self.events,
        );
        if self.snapshot.state == gameplay::GameState::Title {
            self.attract.advance();
        }
        self.audio.dispatch_frame(
            self.events.as_slice(),
            ui_changed,
            &previous_snapshot,
            &self.snapshot,
        );
        let presentation = if self.snapshot.state == gameplay::GameState::Title {
            self.attract.presentation_snapshot()
        } else {
            self.snapshot
        };
        self.visuals.draw(&presentation, self.quality);
    }

    fn reset(&mut self) -> bool {
        self.snapshot = gameplay::GameSnapshot::default();
        self.attract.reset();
        self.held_buttons = ferripak::buttons(0);
        self.audio = fx_audio::synth::FxAudio::new();
        self.visuals.reset();
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(gameplay::save::encode(&self.snapshot).to_vec())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        let Ok(snapshot) = gameplay::save::decode(data) else {
            return false;
        };
        self.snapshot = snapshot;
        self.attract.reset();
        self.held_buttons = ferripak::buttons(0);
        self.audio = fx_audio::synth::FxAudio::new();
        self.visuals.reset();
        true
    }
}

#[cfg(target_arch = "wasm32")]
fn quality_tier(quality: ferripak::Quality) -> visuals::QualityTier {
    match quality {
        ferripak::Quality::Low => visuals::QualityTier::Low,
        ferripak::Quality::Medium => visuals::QualityTier::Medium,
        ferripak::Quality::High => visuals::QualityTier::High,
        ferripak::Quality::Ultra => visuals::QualityTier::Ultra,
    }
}

#[cfg(target_arch = "wasm32")]
ferripak::game!(StarfallBastion);
