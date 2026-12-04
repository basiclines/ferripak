use crate::gameplay::{GameSnapshot, GameState, Polarity};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudSnapshot {
    pub state: GameState,
    pub score: u32,
    pub lives: u8,
    pub polarity: Polarity,
    pub beam_charge: u8,
}

pub fn snapshot(game: &GameSnapshot) -> HudSnapshot {
    HudSnapshot {
        state: game.state,
        score: game.progression.score,
        lives: game.progression.lives,
        polarity: game.player.polarity,
        beam_charge: game.player.beam_charge,
    }
}
