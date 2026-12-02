mod fx_audio;
mod gameplay;
mod visuals;

use ferripak::button::{self, SELECT};
use fx_audio::FxAudio;
use gameplay::{Gameplay, InputFrame};
use visuals::Visuals;

struct PrismBreaker {
    gameplay: Gameplay,
    visuals: Visuals,
    audio: FxAudio,
    previous_buttons: u16,
}

impl ferripak::Game for PrismBreaker {
    const STATE_CAPACITY: usize = 240;

    fn start() -> Self {
        ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
        Self {
            gameplay: Gameplay::new(),
            visuals: Visuals::new(),
            audio: FxAudio::new(),
            previous_buttons: 0,
        }
    }

    fn update(&mut self) {
        let buttons = ferripak::buttons(0);
        let pressed = buttons & !self.previous_buttons;
        self.previous_buttons = buttons;

        let input = InputFrame {
            move_x: axis(buttons, button::RIGHT, button::LEFT),
            precision: buttons & button::B != 0,
            launch: pressed & button::A != 0,
            pause: pressed & button::START != 0,
            quality_cycle: pressed & SELECT != 0,
            ..InputFrame::default()
        };
        let events = self.gameplay.step(input);
        self.audio.dispatch(&events);
        self.visuals.sync_quality(input.quality_cycle);
        self.visuals.draw(self.gameplay.snapshot());
    }

    fn reset(&mut self) -> bool {
        self.gameplay = Gameplay::new();
        self.previous_buttons = 0;
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        None
    }

    fn load_state(&mut self, _data: &[u8]) -> bool {
        false
    }
}

fn axis(buttons: u16, positive: u16, negative: u16) -> f32 {
    (buttons & positive != 0) as i32 as f32 - (buttons & negative != 0) as i32 as f32
}

ferripak::game!(PrismBreaker);
