use crate::gameplay::{InputFrame, Skiff};

pub fn apply_controls(skiff: &mut Skiff, input: InputFrame) {
    skiff.heading = skiff.heading.wrapping_add(input.turn as i16 as u16);
    if input.brake {
        skiff.vx = skiff.vx * 94 / 100;
        skiff.vy = skiff.vy * 94 / 100;
    }
}
