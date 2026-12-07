use super::entities::{GameMode, GameSnapshot};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gameplay {
    frame: u64,
    score: u64,
    stage: u16,
    mode: GameMode,
}

impl Gameplay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(&mut self) -> GameSnapshot {
        self.frame = self.frame.saturating_add(1);
        self.snapshot()
    }

    pub fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            frame: self.frame,
            score: self.score,
            stage: self.stage,
            mode: self.mode,
        }
    }
}
