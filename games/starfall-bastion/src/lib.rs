pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
struct StarfallBastion {
    snapshot: gameplay::GameSnapshot,
    events: gameplay::GameEvents,
}

#[cfg(target_arch = "wasm32")]
impl ferripak::Game for StarfallBastion {
    const STATE_CAPACITY: usize = gameplay::save::SAVE_STATE_SIZE;

    fn start() -> Self {
        raylib::InitWindow();
        ferripak::set_button_label(0, ferripak::button::SELECT, "Cycle FX Quality");
        Self {
            snapshot: gameplay::GameSnapshot::default(),
            events: gameplay::GameEvents::default(),
        }
    }

    fn update(&mut self) {
        gameplay::advance_into(
            &mut self.snapshot,
            gameplay::InputFrame::default(),
            &mut self.events,
        );
    }

    fn reset(&mut self) -> bool {
        self.snapshot = gameplay::GameSnapshot::default();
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
        true
    }
}

#[cfg(target_arch = "wasm32")]
ferripak::game!(StarfallBastion);
