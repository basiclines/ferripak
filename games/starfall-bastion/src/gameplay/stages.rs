pub const QA_BOT_SEED: u32 = 0x5346_4233;
pub const STANDARD_WAVES_PER_STAGE: u8 = 3;
pub const LEADER_WAVE: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageDefinition {
    pub enemy_count: u8,
    pub wave_count: u8,
}

pub const fn first_stage() -> StageDefinition {
    StageDefinition {
        enemy_count: 40,
        wave_count: LEADER_WAVE,
    }
}
