#[cfg(target_arch = "wasm32")]
pub mod arena;
#[cfg(target_arch = "wasm32")]
mod effects;
pub mod hud;
#[cfg(target_arch = "wasm32")]
pub mod meshes;
#[cfg(target_arch = "wasm32")]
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
            Self::Low => "FX LOW",
            Self::Medium => "FX MEDIUM",
            Self::High => "FX HIGH",
            Self::Ultra => "FX ULTRA",
        }
    }
}

pub struct Visuals {
    #[cfg(target_arch = "wasm32")]
    scene: scene::Scene,
}

impl Visuals {
    pub fn new() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            scene: scene::Scene::new(),
        }
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot, quality: QualityTier) {
        #[cfg(target_arch = "wasm32")]
        self.scene.draw(snapshot, quality);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = snapshot;
            let _ = quality;
            ferripak::gpu::clear([8.0 / 255.0, 12.0 / 255.0, 28.0 / 255.0, 1.0]);
        }
    }

    pub fn reset(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.scene.reset();
    }
}
