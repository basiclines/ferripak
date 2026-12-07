pub const TICKS_PER_SECOND: u8 = 60;
pub const WELL_WIDTH: u8 = 8;
pub const WELL_DEPTH: u8 = 8;
pub const WELL_HEIGHT: u8 = 16;
pub const LAYERS_PER_STAGE: u8 = 10;

pub const fn stage_for_cleared_layers(cleared_layers: u32) -> u16 {
    (cleared_layers / LAYERS_PER_STAGE as u32) as u16
}
