use super::super::rules::{SHOCKWAVE_CHARGE, WELL_DEPTH, WELL_HEIGHT, WELL_WIDTH};

pub(super) const SHARD_ORIENTATIONS: u8 = 4;
pub(super) const BOT_SHOCKWAVE_PIECE_INTERVAL: u8 = 7;
pub(super) const BOT_GRAVITY_ROTATION_INTERVAL: u64 = 480;
pub(super) const BOT_GRAVITY_ROTATION_PHASE: u64 = 3;
pub(super) const BOT_FRONTIER_TACTICAL_THRESHOLD: u32 = 48;
pub(super) const BOT_FRONTIER_BLOCKED_PENALTY: i32 = 20_000;
pub(super) const BOT_COLUMN_FILL_DIVISOR: i32 = 2;
pub(super) const BOT_ROW_COMPLETION_BONUS: i32 = 240;
pub(super) const BOT_COLUMN_COMPLETION_BONUS: i32 = 320;
pub(super) const BOT_ADJACENCY_WEIGHT: i32 = 3;
pub(super) const BOT_COMPLETED_BLOCK_WEIGHT: i32 = 16;
pub(super) const BOT_FRAGMENTED_VOID_WEIGHT: i32 = 240;
pub(super) const BOT_SMALL_VOID_PENALTY: i32 = 480;
pub(super) const BOT_TIE_ORIENTATION_SALT: u32 = 0x9E37_79B9;
pub(super) const BOT_TIE_ROW_SALT: u32 = 0x85EB_CA6B;
pub(super) const BOT_TIE_COLUMN_SALT: u32 = 0xC2B2_AE35;
pub(super) const NO_PLACEMENT_SCORE: i32 = i32::MIN;
pub(super) const MAX_LATERAL_EXTENT: usize = if WELL_WIDTH > WELL_DEPTH {
    WELL_WIDTH as usize
} else {
    WELL_DEPTH as usize
};
pub(super) const BOT_PLANE_CAPACITY: usize = WELL_HEIGHT as usize * MAX_LATERAL_EXTENT;
pub(super) const SHOCKWAVE_CHARGE_THRESHOLD: u8 = SHOCKWAVE_CHARGE;
