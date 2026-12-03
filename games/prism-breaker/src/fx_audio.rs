use crate::gameplay::GameEvent;

pub struct FxAudio;

impl FxAudio {
    pub fn new() -> Self {
        Self
    }

    pub fn dispatch(&mut self, _events: &[GameEvent]) {}
}
