pub const BOARD_COLUMNS: usize = 23;
pub const BOARD_ROWS: usize = 21;
pub const SIMULATION_HZ: u32 = 60;
pub const WAVE_TICKS: u32 = 45 * SIMULATION_HZ;
pub const DEW_LIGHTS_PER_WAVE: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageSeed(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveSeed(pub u32);

pub const fn stage_seed(base_seed: u32, stage: u8) -> StageSeed {
    StageSeed(base_seed ^ (stage as u32).wrapping_mul(0x9e37_79b9))
}

pub const fn wave_seed(stage: StageSeed, wave: u8) -> WaveSeed {
    WaveSeed(stage.0 ^ (wave as u32).wrapping_mul(0x85eb_ca6b))
}
