use super::entities::Direction;

pub const STICK_DEADZONE: f32 = 0.30;

const UP: u16 = 1 << 4;
const DOWN: u16 = 1 << 5;
const LEFT: u16 = 1 << 6;
const RIGHT: u16 = 1 << 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DpadInput {
    NoInput,
    Direction(Direction),
    Conflicting,
}

pub fn dpad_direction(buttons: u16) -> DpadInput {
    let up = buttons & UP != 0;
    let down = buttons & DOWN != 0;
    let left = buttons & LEFT != 0;
    let right = buttons & RIGHT != 0;
    if (up && down) || (left && right) {
        return DpadInput::Conflicting;
    }
    if up {
        DpadInput::Direction(Direction::North)
    } else if down {
        DpadInput::Direction(Direction::South)
    } else if left {
        DpadInput::Direction(Direction::West)
    } else if right {
        DpadInput::Direction(Direction::East)
    } else {
        DpadInput::NoInput
    }
}

pub fn analog_direction(x: f32, y: f32) -> Option<Direction> {
    if x.abs() > y.abs() && x != 0.0 {
        Some(if x < 0.0 {
            Direction::West
        } else {
            Direction::East
        })
    } else if y != 0.0 {
        Some(if y < 0.0 {
            Direction::North
        } else {
            Direction::South
        })
    } else {
        None
    }
}
