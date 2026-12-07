use super::entities::{Coord, Gravity, Shard};

pub const TICKS_PER_SECOND: u8 = 60;
pub const WELL_WIDTH: u8 = 8;
pub const WELL_DEPTH: u8 = 8;
pub const WELL_HEIGHT: u8 = 16;
pub const LAYERS_PER_STAGE: u8 = 10;
pub const GRAVITY_BASE_FRAMES: u16 = 48;
pub const GRAVITY_STAGE_STEP: u16 = 4;
pub const GRAVITY_MIN_FRAMES: u16 = 2;
pub const SOFT_DROP_FRAMES: u16 = 2;
pub const GROUND_LOCK_GRACE: u8 = 30;
pub const MAX_LOCK_RESETS: u8 = 8;
pub const HORIZONTAL_REPEAT_DELAY: u8 = 10;
pub const HORIZONTAL_REPEAT_RATE: u8 = 2;
pub const INPUT_BUFFER_FRAMES: u8 = 6;
pub const PLACEMENT_GRACE_FRAMES: u8 = 6;
pub const GRAVITY_ROTATION_COOLDOWN: u8 = 12;
pub const CLEAR_ANIMATION_FRAMES: u8 = 18;
pub const SHOCKWAVE_CHARGE: u8 = 4;
pub const MAX_CHARGE: u8 = 4;
pub const SHOCKWAVE_RADIUS: i8 = 1;

pub const fn stage_for_cleared_layers(cleared_layers: u32) -> u16 {
    (cleared_layers / LAYERS_PER_STAGE as u32) as u16
}

pub const fn gravity_interval(stage: u16) -> u16 {
    let reduction = GRAVITY_STAGE_STEP * if stage < 10 { stage } else { 10 };
    let interval = GRAVITY_BASE_FRAMES.saturating_sub(reduction);
    if interval < GRAVITY_MIN_FRAMES {
        GRAVITY_MIN_FRAMES
    } else {
        interval
    }
}

pub const fn layer_score(layers: u8, stage: u16) -> u64 {
    100 * layers as u64 * layers as u64 * (stage as u64 + 1)
}

pub const fn combo_score(stage: u16) -> u64 {
    50 * (stage as u64 + 1)
}

pub fn shard_cells(shard: Shard, gravity: Gravity) -> [Coord; 4] {
    shard.cells.map(|cell| {
        let (u, v) = match shard.orientation & 3 {
            0 => (cell.x, cell.y),
            1 => (-cell.y, cell.x),
            2 => (-cell.x, -cell.y),
            _ => (cell.y, -cell.x),
        };
        let offset = match gravity.axis() {
            0 => Coord::new(0, v, u),
            _ => Coord::new(u, v, 0),
        };
        shard.anchor.shifted(offset)
    })
}

pub fn stage_for_layer_count(stage: u16, layers: u8) -> (u16, u8) {
    let accumulated = layers.saturating_add(1);
    if accumulated >= LAYERS_PER_STAGE {
        (stage.saturating_add(1), accumulated - LAYERS_PER_STAGE)
    } else {
        (stage, accumulated)
    }
}
