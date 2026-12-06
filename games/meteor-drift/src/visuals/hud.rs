use crate::gameplay::{GameMode, GameSnapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudState {
    pub title: &'static str,
    pub score: u32,
    pub wave: u16,
    pub paused: bool,
}

pub fn state(snapshot: &GameSnapshot) -> HudState {
    let title = match snapshot.mode {
        GameMode::Attract => "METEOR DRIFT",
        GameMode::Playing => "SALVAGE RUN",
        GameMode::Paused => "PAUSED",
        GameMode::StageClear => "BELT CLEARED",
        GameMode::GameOver => "RUN ENDED",
    };
    HudState {
        title,
        score: snapshot.score,
        wave: snapshot.wave,
        paused: snapshot.mode == GameMode::Paused,
    }
}
