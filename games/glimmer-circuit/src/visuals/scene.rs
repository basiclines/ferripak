use crate::{gameplay::GameSnapshot, visuals::QualityTier};

#[derive(Default)]
pub struct Scene;

impl Scene {
    pub fn new() -> Self {
        Self
    }

    pub fn draw(&mut self, _snapshot: &GameSnapshot, _quality_tier: QualityTier) {}
}
