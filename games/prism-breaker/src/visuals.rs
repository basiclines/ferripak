use ferripak::Quality;

use crate::gameplay::GameplaySnapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl FxQuality {
    fn from_quality(quality: Quality) -> Self {
        match quality {
            Quality::Low => Self::Low,
            Quality::Medium => Self::Medium,
            Quality::High => Self::High,
            Quality::Ultra => Self::Ultra,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }
}

pub struct Visuals {
    quality: FxQuality,
    last_core_quality: Option<Quality>,
}

impl Visuals {
    pub fn new() -> Self {
        let last_core_quality = ferripak::quality();
        Self {
            quality: last_core_quality.map_or(FxQuality::High, FxQuality::from_quality),
            last_core_quality,
        }
    }

    pub fn sync_quality(&mut self, cycle: bool) {
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = core_quality.map_or(FxQuality::High, FxQuality::from_quality);
            self.last_core_quality = core_quality;
        } else if cycle {
            self.quality = self.quality.next();
        }
    }

    pub fn draw(&self, _gameplay: &GameplaySnapshot) {
        ferripak::gpu::clear([10.0 / 255.0, 14.0 / 255.0, 30.0 / 255.0, 1.0]);
    }
}
