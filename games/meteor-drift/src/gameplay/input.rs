use crate::gameplay::InputFrame;

pub(crate) const PAUSE_BUTTON: u16 = 1 << 0;
pub(crate) const FIRE_BUTTON: u16 = 1 << 1;
pub(crate) const BURST_BUTTON: u16 = 1 << 2;
pub(crate) const SELECT_BUTTON: u16 = 1 << 3;
pub(crate) const START_BUTTON: u16 = 1 << 4;

pub(crate) fn has_player_input(input: InputFrame) -> bool {
    input.turn != 0 || input.thrust || input.brake || input.fire || input.gravity_burst
}

pub(crate) fn edges(previous: u16, input: InputFrame) -> u16 {
    mask(input) & !previous
}

pub(crate) fn mask(input: InputFrame) -> u16 {
    (u16::from(input.pause) * PAUSE_BUTTON)
        | (u16::from(input.fire) * FIRE_BUTTON)
        | (u16::from(input.gravity_burst) * BURST_BUTTON)
        | (u16::from(input.select) * SELECT_BUTTON)
        | (u16::from(input.start) * START_BUTTON)
}
