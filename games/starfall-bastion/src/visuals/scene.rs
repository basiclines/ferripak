use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QualityTier {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

#[derive(Default)]
pub struct Scene {
    quality: QualityTier,
}

impl Scene {
    pub fn quality(&self) -> QualityTier {
        self.quality
    }

    pub fn set_quality(&mut self, quality: QualityTier) {
        self.quality = quality;
    }

    pub fn draw(&self, snapshot: &GameSnapshot) {
        let _ = snapshot;
    }
}
