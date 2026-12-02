use crate::gameplay::GameEvent;

pub enum AudioEvent {
    Menu,
    Launch,
    PaddleBounce,
    WallBounce,
    BrickHit,
    PrismHit,
    OrbSplit,
    PulseCatch,
    Guardian,
    Combo,
    WaveClear,
    LifeLost,
    Pause,
    QualityChange,
}

pub struct FxAudio;

impl FxAudio {
    pub fn new() -> Self {
        Self
    }

    pub fn dispatch(&mut self, _events: &[GameEvent]) {}
}
