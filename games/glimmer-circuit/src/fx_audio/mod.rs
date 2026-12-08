pub mod camera;
pub mod synth;

pub struct FxAudio;

impl FxAudio {
    pub fn new() -> Self {
        Self
    }

    pub fn update(&mut self) {}
}

impl Default for FxAudio {
    fn default() -> Self {
        Self::new()
    }
}
