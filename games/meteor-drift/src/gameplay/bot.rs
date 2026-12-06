use crate::gameplay::InputFrame;

pub fn input_for_tick(seed: u32, tick: u64) -> InputFrame {
    let mut value = seed ^ tick as u32 ^ (tick >> 32) as u32;
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    InputFrame {
        turn: match (value >> 4) & 3 {
            0 => -1,
            1 => 1,
            _ => 0,
        },
        thrust: value & 1 != 0,
        brake: value & 2 != 0,
        fire: value & 7 == 0,
        gravity_burst: value & 31 == 0,
        pause: false,
    }
}
