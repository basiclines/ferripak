use crate::gameplay::{
    input::{self, DpadInput},
    rules::InputFrame,
};
use ferripak::button::{A, B, DOWN, L, LEFT, R, RIGHT, SELECT, START, UP, X};

pub(super) fn set_controller_labels() {
    ferripak::set_button_label(0, UP, "Move North");
    ferripak::set_button_label(0, DOWN, "Move South");
    ferripak::set_button_label(0, LEFT, "Move West");
    ferripak::set_button_label(0, RIGHT, "Move East");
    ferripak::set_button_label(0, A, "Open Phase Gate");
    ferripak::set_button_label(0, B, "Place Light Ribbon");
    ferripak::set_button_label(0, L, "Short Ribbon");
    ferripak::set_button_label(0, R, "Long Ribbon");
    ferripak::set_button_label(0, X, "Toggle Camera");
    ferripak::set_button_label(0, START, "Start / Pause");
    ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
}

pub(super) fn read_input(held: u16) -> InputFrame {
    let direction = match input::dpad_direction(held) {
        DpadInput::Direction(direction) => Some(direction),
        DpadInput::Conflicting => None,
        DpadInput::NoInput => {
            let (x, y) = ferripak::stick_left(0);
            let magnitude = (x * x + y * y).sqrt();
            if ferripak::apply_deadzone(magnitude, input::STICK_DEADZONE) > 0.0 {
                input::analog_direction(x, y)
            } else {
                None
            }
        }
    };
    InputFrame {
        direction,
        start: held & START != 0,
        open_gate: held & A != 0,
        place_ribbon: held & B != 0,
        short_ribbon: held & L != 0,
        long_ribbon: held & R != 0,
        toggle_camera: held & X != 0,
    }
}
