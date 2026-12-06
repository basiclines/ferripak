use crate::gameplay::{GameMode, GameSnapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneFrame {
    pub tick: u64,
    pub mode: GameMode,
    pub score: u32,
    pub wave: u16,
    pub skiff_position: (i32, i32),
}

pub fn build(snapshot: &GameSnapshot) -> SceneFrame {
    SceneFrame {
        tick: snapshot.tick,
        mode: snapshot.mode,
        score: snapshot.score,
        wave: snapshot.wave,
        skiff_position: (snapshot.skiff.x, snapshot.skiff.y),
    }
}
