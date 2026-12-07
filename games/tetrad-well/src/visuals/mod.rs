pub mod hud;
pub mod meshes;
pub mod postfx;
pub mod scene;
pub mod shaders;

use crate::gameplay::GameSnapshot;
use ferripak::Quality;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl FxQuality {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub const fn from_core(quality: Quality) -> Self {
        match quality {
            Quality::Low => Self::Low,
            Quality::Medium => Self::Medium,
            Quality::High => Self::High,
            Quality::Ultra => Self::Ultra,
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
            Self::Low => "FX LOW",
            Self::Medium => "FX MEDIUM",
            Self::High => "FX HIGH",
            Self::Ultra => "FX ULTRA",
        }
    }
}

pub struct Visuals {
    quality: FxQuality,
    last_core_quality: Option<Quality>,
    select_was_down: bool,
    #[cfg(target_arch = "wasm32")]
    scene: scene::Scene,
}

impl Visuals {
    pub fn new() -> Self {
        let last_core_quality = ferripak::quality();
        let quality = last_core_quality.map_or(FxQuality::High, FxQuality::from_core);
        Self {
            quality,
            last_core_quality,
            select_was_down: false,
            #[cfg(target_arch = "wasm32")]
            scene: scene::Scene::new(),
        }
    }

    pub fn quality(&self) -> FxQuality {
        self.quality
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = core_quality.map_or(FxQuality::High, FxQuality::from_core);
            self.last_core_quality = core_quality;
        }

        let select_down = ferripak::buttons(0) & ferripak::button::SELECT != 0;
        if select_down && !self.select_was_down {
            self.quality = self.quality.next();
        }
        self.select_was_down = select_down;

        #[cfg(target_arch = "wasm32")]
        self.scene.draw(snapshot, self.quality);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = snapshot;
            ferripak::gpu::clear([8.0 / 255.0, 12.0 / 255.0, 24.0 / 255.0, 1.0]);
        }
    }
}

impl Default for Visuals {
    fn default() -> Self {
        Self::new()
    }
}
