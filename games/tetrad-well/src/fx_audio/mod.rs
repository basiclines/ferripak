pub mod camera;
pub mod synth;

#[derive(Clone, Copy, Debug, Default)]
pub struct FxAudio;

impl FxAudio {
    pub const fn new() -> Self {
        Self
    }

    pub fn update(&mut self) {}
}
