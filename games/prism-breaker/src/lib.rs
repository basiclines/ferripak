mod fx_audio;
pub mod gameplay;
mod visuals;

use ferripak::button::{self, R3, SELECT, X, Y};
use fx_audio::FxAudio;
use gameplay::{Gameplay, InputFrame, decode_persistent};
use visuals::Visuals;

#[cfg(target_arch = "wasm32")]
use raylib::InitWindow;

struct PrismBreaker {
    gameplay: Gameplay,
    visuals: Visuals,
    audio: FxAudio,
    previous_visual_buttons: u16,
    hit_stop_ticks: u8,
}

impl ferripak::Game for PrismBreaker {
    const STATE_CAPACITY: usize = 240;

    fn start() -> Self {
        #[cfg(target_arch = "wasm32")]
        InitWindow();
        ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
        ferripak::set_button_label(0, X, "Toggle Camera");
        ferripak::set_button_label(0, Y, "Toggle Path Guide");
        ferripak::set_button_label(0, R3, "Reduced Motion");
        let mut saved = [0u8; 32];
        let length = ferripak::save::read(&mut saved);
        let record = decode_persistent(&saved[..length.min(saved.len())]);
        Self {
            gameplay: Gameplay::new().with_persistent_record(record),
            visuals: Visuals::new(),
            audio: FxAudio::new(),
            previous_visual_buttons: 0,
            hit_stop_ticks: 0,
        }
    }

    fn update(&mut self) {
        let buttons = ferripak::buttons(0);
        let previous = self.gameplay.previous_buttons();
        let visual_pressed = buttons & !self.previous_visual_buttons;
        self.previous_visual_buttons = buttons;
        let held = ((buttons & button::A != 0) as u8)
            | (((buttons & button::START != 0) as u8) << 1)
            | (((buttons & SELECT != 0) as u8) << 2);
        let select_pressed = held & 0x04 != 0 && previous & 0x04 == 0;
        let (stick_x, _) = ferripak::stick_left(0);
        let analog_x = ferripak::apply_deadzone(stick_x, 0.18);
        let digital_x = (buttons & button::RIGHT != 0) as i32 as f32
            - (buttons & button::LEFT != 0) as i32 as f32;
        let mut move_x = (digital_x + analog_x).clamp(-1.0, 1.0);
        let shoulders =
            (buttons & button::R != 0) as i32 as f32 - (buttons & button::L != 0) as i32 as f32;
        let mut precision = buttons & button::B != 0;
        if move_x.abs() < f32::EPSILON && shoulders != 0.0 {
            move_x = shoulders * (0.10 / 0.22);
            precision = false;
        }

        let camera_frozen = self.hit_stop_ticks > 0;
        let input = InputFrame {
            move_x,
            precision,
            launch_held: buttons & button::A != 0,
            camera_toggle: visual_pressed & button::X != 0,
            guide_toggle: visual_pressed & button::Y != 0,
            quality_cycle: select_pressed,
            hit_stop: camera_frozen,
            held_buttons: held,
            ..InputFrame::default()
        };
        let events = self.gameplay.step(input);
        if camera_frozen {
            self.hit_stop_ticks = self.hit_stop_ticks.saturating_sub(1);
        } else if let Some(break_event) = events
            .iter()
            .find(|event| event.kind == gameplay::GameEventKind::GuardianBreak)
        {
            self.hit_stop_ticks = if break_event.value == 0 { 4 } else { 2 };
        }
        let quality_changed = self.visuals.sync_quality(select_pressed);
        let reduced_motion_toggled = visual_pressed & R3 != 0;
        if reduced_motion_toggled {
            self.visuals.toggle_reduced_motion();
        }
        if self.gameplay.persistence_dirty() {
            ferripak::save::write(&self.gameplay.persistent_bytes());
            self.gameplay.mark_persisted();
        }
        self.audio.dispatch(
            &events,
            quality_changed || reduced_motion_toggled || visual_pressed & (X | Y) != 0,
        );
        self.visuals
            .draw(self.gameplay.snapshot(), &events, camera_frozen);
    }

    fn reset(&mut self) -> bool {
        self.gameplay.reset();
        self.visuals.reset();
        self.previous_visual_buttons = 0;
        self.hit_stop_ticks = 0;
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(self.gameplay.encode_state().to_vec())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        match Gameplay::decode_state(data) {
            Ok(gameplay) => {
                self.gameplay = gameplay;
                self.visuals.reset();
                self.previous_visual_buttons = ferripak::buttons(0);
                self.hit_stop_ticks = 0;
                true
            }
            Err(error) => {
                ferripak::trace(&format!("Rejected Prism Breaker state: {error:?}"));
                false
            }
        }
    }
}

ferripak::game!(PrismBreaker);
