use ferripak::{apply_deadzone, button};

use crate::gameplay::{Direction, InputFrame};

const STICK_DEADZONE: f32 = 0.18;
const STICK_PRESS: f32 = 0.55;
const STICK_RELEASE: f32 = 0.35;
const RELEASE_TICKS: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RetroPadState {
    pub buttons: u16,
    pub left_stick: (f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CartridgeInput {
    pub frame: InputFrame,
    pub select_pressed: bool,
    pub camera_toggle_pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug)]
pub struct InputBridge {
    previous_buttons: u16,
    analog_armed: bool,
    release_ticks: u8,
    last_hop_axis: Option<Axis>,
}

impl Default for InputBridge {
    fn default() -> Self {
        Self {
            previous_buttons: 0,
            analog_armed: true,
            release_ticks: 0,
            last_hop_axis: None,
        }
    }
}

impl InputBridge {
    pub fn sample(&mut self, pad: RetroPadState) -> CartridgeInput {
        let rising = pad.buttons & !self.previous_buttons;
        self.previous_buttons = pad.buttons;

        let stick_x = apply_deadzone(pad.left_stick.0, STICK_DEADZONE);
        let stick_y = apply_deadzone(-pad.left_stick.1, STICK_DEADZONE);
        let strength = stick_x.abs().max(stick_y.abs());

        if strength < STICK_RELEASE {
            self.release_ticks = self.release_ticks.saturating_add(1);
            if self.release_ticks >= RELEASE_TICKS {
                self.analog_armed = true;
            }
        } else {
            self.release_ticks = 0;
        }

        let analog_direction = if strength >= STICK_PRESS && self.analog_armed {
            self.analog_armed = false;
            resolve_direction(stick_x, stick_y, self.last_hop_axis)
        } else {
            None
        };

        let dpad_edges = rising & (button::UP | button::DOWN | button::LEFT | button::RIGHT);
        let dpad_direction = if dpad_edges != 0 {
            let horizontal = i8::from(pad.buttons & button::RIGHT != 0)
                - i8::from(pad.buttons & button::LEFT != 0);
            let vertical =
                i8::from(pad.buttons & button::UP != 0) - i8::from(pad.buttons & button::DOWN != 0);
            resolve_direction(
                f32::from(horizontal),
                f32::from(vertical),
                self.last_hop_axis,
            )
        } else {
            None
        };

        let shoulder_edges = rising & (button::L | button::R);
        let shoulder_direction = match shoulder_edges & (button::L | button::R) {
            button::L => Some(Direction::West),
            button::R => Some(Direction::East),
            _ => None,
        };
        let confirm_edge = rising & button::A != 0;
        let start_edge = rising & button::START != 0;

        CartridgeInput {
            frame: InputFrame {
                hop: dpad_direction.or(shoulder_direction).or(analog_direction),
                brake: pad.buttons & button::B != 0,
                pause: start_edge,
                start: confirm_edge || start_edge,
                rewind: confirm_edge,
            },
            select_pressed: rising & button::SELECT != 0,
            camera_toggle_pressed: rising & button::X != 0,
        }
    }

    pub fn record_hop(&mut self, direction: Direction) {
        self.last_hop_axis = Some(match direction {
            Direction::East | Direction::West => Axis::Horizontal,
            Direction::North | Direction::South => Axis::Vertical,
        });
    }
}

fn resolve_direction(x: f32, y: f32, last_axis: Option<Axis>) -> Option<Direction> {
    if x == 0.0 && y == 0.0 {
        return None;
    }

    let horizontal =
        x.abs() > y.abs() || (x.abs() == y.abs() && last_axis == Some(Axis::Horizontal));
    Some(if horizontal {
        if x < 0.0 {
            Direction::West
        } else {
            Direction::East
        }
    } else if y < 0.0 {
        Direction::South
    } else {
        Direction::North
    })
}
