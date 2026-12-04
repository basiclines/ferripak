pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
struct StarfallBastion {
    snapshot: gameplay::GameSnapshot,
    events: gameplay::GameEvents,
    visuals: visuals::Visuals,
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
        Self {
            snapshot: gameplay::GameSnapshot::default(),
            events: gameplay::GameEvents::default(),
            visuals: visuals::Visuals::new(),
            quality: last_core_quality.map_or(visuals::QualityTier::High, quality_tier),
            last_core_quality,
            held_buttons: ferripak::buttons(0),
        }
    }

    fn update(&mut self) {
        let buttons = ferripak::buttons(0);
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.last_core_quality = core_quality;
            if let Some(core_quality) = core_quality {
                self.quality = quality_tier(core_quality);
            }
        } else if buttons & !self.held_buttons & ferripak::button::SELECT != 0 {
            self.quality = self.quality.next();
        }
        self.held_buttons = buttons;

        gameplay::advance_into(
            &mut self.snapshot,
            gameplay::InputFrame::default(),
            &mut self.events,
        );
        self.visuals.draw(&self.snapshot, self.quality);
    }

    fn reset(&mut self) -> bool {
        self.snapshot = gameplay::GameSnapshot::default();
        self.held_buttons = ferripak::buttons(0);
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
        self.held_buttons = ferripak::buttons(0);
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
