use crate::gameplay::{InputFrame, Skiff};

pub const BRAKE_VELOCITY_SCALE_NUMERATOR: i32 = 94;
pub const BRAKE_VELOCITY_SCALE_DENOMINATOR: i32 = 100;

pub fn apply_controls(skiff: &mut Skiff, input: InputFrame) {
    skiff.heading = skiff.heading.wrapping_add(input.turn as i16 as u16);
    if input.brake {
        skiff.vx = skiff.vx * BRAKE_VELOCITY_SCALE_NUMERATOR / BRAKE_VELOCITY_SCALE_DENOMINATOR;
        skiff.vy = skiff.vy * BRAKE_VELOCITY_SCALE_NUMERATOR / BRAKE_VELOCITY_SCALE_DENOMINATOR;
    }
}
