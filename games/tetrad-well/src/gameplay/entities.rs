#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    Title,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameSnapshot {
    pub frame: u64,
    pub score: u64,
    pub stage: u16,
    pub mode: GameMode,
}
