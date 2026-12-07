pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
mod cartridge {
    use super::{
        fx_audio::{FxAudio, play_batch},
        gameplay::{
            Gameplay, InputFrame,
            entities::{
                INPUT_HARD_DROP, INPUT_HOLD, INPUT_MOVE_NEG_U, INPUT_MOVE_NEG_V, INPUT_MOVE_POS_U,
                INPUT_MOVE_POS_V, INPUT_ROTATE_GRAVITY, INPUT_ROTATE_SHARD, INPUT_SELECT,
                INPUT_SHOCKWAVE, INPUT_SOFT_DROP, INPUT_START,
            },
            save::{
                HIGH_SCORE_LEN, STATE_CAPACITY as GAME_STATE_CAPACITY, decode_high_score,
                encode_high_score,
            },
        },
        visuals::Visuals,
    };
    use ferripak::Game;
    use ferripak::button::{L3, R3, SELECT};
    use raylib::InitWindow;

    struct TetradWell {
        gameplay: Gameplay,
        visuals: Visuals,
        fx_audio: FxAudio,
    }

    impl Game for TetradWell {
        const STATE_CAPACITY: usize = GAME_STATE_CAPACITY;

        fn start() -> Self {
            InitWindow();
            ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
            ferripak::set_button_label(0, L3, "Toggle Camera Mode");
            ferripak::set_button_label(0, R3, "Toggle Reduced Motion");
            let mut saved = [0; HIGH_SCORE_LEN];
            let saved_len = ferripak::save::read(&mut saved);
            let saved = &saved[..saved_len.min(HIGH_SCORE_LEN)];
            let best_score = if saved.iter().all(|byte| *byte == 0) {
                0
            } else {
                match decode_high_score(saved) {
                    Ok(score) => score,
                    Err(error) => {
                        ferripak::trace(&format!("Rejected Tetrad Well high score: {error:?}"));
                        0
                    }
                }
            };
            let mut gameplay = Gameplay::new();
            gameplay.set_best_score(best_score);
            Self {
                gameplay,
                visuals: Visuals::new(),
                fx_audio: FxAudio::new(),
            }
        }

        fn update(&mut self) {
            let buttons = ferripak::buttons(0);
            let (stick_x, stick_y) = ferripak::stick_left(0);
            let stick_x = ferripak::apply_deadzone(stick_x, 0.35);
            let stick_y = ferripak::apply_deadzone(stick_y, 0.35);
            let mut input_buttons = 0;
            if buttons & ferripak::button::UP != 0 {
                input_buttons |= INPUT_MOVE_NEG_U;
            }
            if buttons & ferripak::button::DOWN != 0 {
                input_buttons |= INPUT_MOVE_POS_U;
            }
            if buttons & ferripak::button::LEFT != 0 {
                input_buttons |= INPUT_MOVE_NEG_V;
            }
            if buttons & ferripak::button::RIGHT != 0 {
                input_buttons |= INPUT_MOVE_POS_V;
            }
            if stick_x.abs() >= stick_y.abs() {
                if stick_x < 0.0 {
                    input_buttons |= INPUT_MOVE_NEG_V;
                } else if stick_x > 0.0 {
                    input_buttons |= INPUT_MOVE_POS_V;
                }
            } else if stick_y < 0.0 {
                input_buttons |= INPUT_MOVE_NEG_U;
            } else if stick_y > 0.0 {
                input_buttons |= INPUT_MOVE_POS_U;
            }
            input_buttons |= ((buttons & ferripak::button::A != 0) as u16) * INPUT_ROTATE_SHARD
                | ((buttons & ferripak::button::B != 0) as u16) * INPUT_HOLD
                | ((buttons & ferripak::button::X != 0) as u16) * INPUT_ROTATE_GRAVITY
                | ((buttons & ferripak::button::Y != 0) as u16) * INPUT_SHOCKWAVE
                | ((buttons & ferripak::button::L != 0) as u16) * INPUT_SOFT_DROP
                | ((buttons & ferripak::button::R != 0) as u16) * INPUT_HARD_DROP
                | ((buttons & ferripak::button::START != 0) as u16) * INPUT_START
                | ((buttons & SELECT != 0) as u16) * INPUT_SELECT;
            let input = InputFrame {
                buttons: input_buttons,
            };
            if input_buttons != 0 {
                self.gameplay.disable_bot();
            }
            let previous_best = self.gameplay.snapshot().best_score;
            let snapshot = if input_buttons == 0 && self.gameplay.bot_active() {
                self.gameplay.tick()
            } else {
                self.gameplay.tick_with_input(input)
            };
            if snapshot.best_score > previous_best {
                ferripak::save::write(&encode_high_score(snapshot.best_score));
            }
            let events = self.gameplay.events();
            self.visuals.update(&snapshot, events, buttons);
            let cues = self.fx_audio.update(
                events,
                &snapshot,
                buttons,
                self.visuals.reduced_motion(),
                ferripak::camera_mode(),
            );
            play_batch(&cues);
            self.visuals.draw(
                &snapshot,
                self.fx_audio.camera_pose(),
                self.fx_audio.camera_mode(),
            );
        }

        fn save_state(&self) -> Option<Vec<u8>> {
            Some(self.gameplay.save_state())
        }

        fn load_state(&mut self, data: &[u8]) -> bool {
            let persistent_best = self.gameplay.snapshot().best_score;
            match self.gameplay.load_state(data) {
                Ok(()) => {
                    self.gameplay.set_best_score(persistent_best);
                    let best_score = self.gameplay.snapshot().best_score;
                    if best_score > persistent_best {
                        ferripak::save::write(&encode_high_score(best_score));
                    }
                    self.visuals = Visuals::new();
                    self.fx_audio = FxAudio::new();
                    true
                }
                Err(error) => {
                    ferripak::trace(&format!("Rejected Tetrad Well save state: {error:?}"));
                    false
                }
            }
        }
    }

    ferripak::game!(TetradWell);
}
