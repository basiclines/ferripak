use crate::gameplay::{GameMode, GameSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    pub mode: GameMode,
    pub score: u32,
    pub lives: u8,
    pub stage_ticks_remaining: u32,
}

pub const fn build(snapshot: &GameSnapshot) -> HudFrame {
    HudFrame {
        mode: snapshot.mode,
        score: snapshot.score,
        lives: snapshot.courier.lives,
        stage_ticks_remaining: super::super::gameplay::state::STAGE_TICKS
            .saturating_sub(snapshot.stage_ticks),
    }
}
