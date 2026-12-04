#[cfg(target_arch = "wasm32")]
pub mod arena;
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
    fn from_core(quality: ferripak::Quality) -> Self {
        match quality {
            ferripak::Quality::Low => Self::Low,
            ferripak::Quality::Medium => Self::Medium,
            ferripak::Quality::High => Self::High,
            ferripak::Quality::Ultra => Self::Ultra,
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
    quality: QualityTier,
    last_core_quality: Option<ferripak::Quality>,
    held_buttons: u16,
    #[cfg(target_arch = "wasm32")]
    scene: scene::Scene,
}

impl Visuals {
    pub fn new() -> Self {
        let last_core_quality = ferripak::quality();
        let quality = last_core_quality.map_or(QualityTier::High, QualityTier::from_core);
        Self {
            quality,
            last_core_quality,
            held_buttons: ferripak::buttons(0),
            #[cfg(target_arch = "wasm32")]
            scene: scene::Scene::new(),
        }
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        let buttons = ferripak::buttons(0);
        let select_pressed = buttons & !self.held_buttons & ferripak::button::SELECT != 0;
        self.held_buttons = buttons;

        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.last_core_quality = core_quality;
            if let Some(core_quality) = core_quality {
                self.quality = QualityTier::from_core(core_quality);
            }
        } else if select_pressed {
            self.quality = self.quality.next();
        }

        #[cfg(target_arch = "wasm32")]
        self.scene.draw(snapshot, self.quality);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = snapshot;
            ferripak::gpu::clear([8.0 / 255.0, 12.0 / 255.0, 28.0 / 255.0, 1.0]);
        }
    }

    pub fn reset(&mut self) {
        self.held_buttons = ferripak::buttons(0);
        #[cfg(target_arch = "wasm32")]
        self.scene.reset();
    }
}
