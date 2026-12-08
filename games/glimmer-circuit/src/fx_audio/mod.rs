pub mod camera;
pub mod synth;

use crate::gameplay::GameEvent;

pub struct FxAudio;

impl FxAudio {
    pub fn new() -> Self {
        Self
    }

    pub fn update(&mut self, _events: &[GameEvent]) {}
}

impl Default for FxAudio {
    fn default() -> Self {
        Self::new()
    }
}
