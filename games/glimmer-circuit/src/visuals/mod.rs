#[cfg(target_arch = "wasm32")]
mod effects;
pub mod hud;
#[cfg(target_arch = "wasm32")]
mod lighting;
pub mod meshes;
#[cfg(target_arch = "wasm32")]
mod palette;
pub mod postfx;
pub mod scene;
pub mod shaders;

use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QualityTier {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl QualityTier {
    pub const fn from_core_quality(quality: ferripak::Quality) -> Self {
        match quality {
            ferripak::Quality::Low => Self::Low,
            ferripak::Quality::Medium => Self::Medium,
            ferripak::Quality::High => Self::High,
            ferripak::Quality::Ultra => Self::Ultra,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Ultra => "Ultra",
        }
    }
}

pub const fn synchronize_quality_tier(
    current: QualityTier,
    select_edge: bool,
    core_override: Option<QualityTier>,
) -> QualityTier {
    match core_override {
        Some(quality_tier) => quality_tier,
        None if select_edge => current.next(),
        None => current,
    }
}

pub struct Visuals {
    scene: scene::Scene,
    quality_tier: QualityTier,
}

impl Visuals {
    pub fn new() -> Self {
        Self {
            scene: scene::Scene::new(),
            quality_tier: QualityTier::High,
        }
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        self.scene.draw(snapshot, self.quality_tier);
    }

    pub fn set_quality_tier(&mut self, quality_tier: QualityTier) {
        self.quality_tier = quality_tier;
    }
}

impl Default for Visuals {
    fn default() -> Self {
        Self::new()
    }
}
