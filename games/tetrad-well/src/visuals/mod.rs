pub mod effects;
pub mod hud;
pub mod meshes;
pub mod postfx;
pub mod scene;
pub mod shaders;

use crate::fx_audio::camera::CameraPose;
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

    pub const fn uses_post_processing(self) -> bool {
        !matches!(self, Self::Low)
    }

    pub const fn uses_reflection(self) -> bool {
        matches!(self, Self::High | Self::Ultra)
    }

    pub const fn uses_showcase_meshes(self) -> bool {
        matches!(self, Self::Ultra)
    }

    pub const fn bloom_threshold(self) -> f32 {
        match self {
            Self::Low => 1.0,
            Self::Medium => 0.42,
            Self::High => 0.62,
            Self::Ultra => 0.68,
        }
    }

    pub const fn bloom_strength(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Medium => 210,
            Self::High => 142,
            Self::Ultra => 112,
        }
    }

    pub const fn profile(self) -> QualityProfile {
        match self {
            Self::Low => QualityProfile {
                bloom_divisor: None,
                reflection_strength: 0.0,
                floor_alpha: 255,
                detailed_geometry: false,
            },
            Self::Medium => QualityProfile {
                bloom_divisor: Some(4),
                reflection_strength: 0.0,
                floor_alpha: 255,
                detailed_geometry: false,
            },
            Self::High => QualityProfile {
                bloom_divisor: Some(2),
                reflection_strength: 0.96,
                floor_alpha: 196,
                detailed_geometry: false,
            },
            Self::Ultra => QualityProfile {
                bloom_divisor: Some(2),
                reflection_strength: 0.99,
                floor_alpha: 196,
                detailed_geometry: true,
            },
        }
    }

    pub const fn particle_budget(self) -> usize {
        match self {
            Self::Low => 12,
            Self::Medium => 36,
            Self::High => 64,
            Self::Ultra => 96,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualityProfile {
    pub bloom_divisor: Option<u8>,
    pub reflection_strength: f32,
    pub floor_alpha: u8,
    pub detailed_geometry: bool,
}

pub const fn toggle_on_press(active: bool, down: bool, was_down: bool) -> bool {
    if down && !was_down { !active } else { active }
}

pub struct Visuals {
    quality: FxQuality,
    last_core_quality: Option<Quality>,
    select_was_down: bool,
    r3_was_down: bool,
    reduced_motion: bool,
    effects: effects::VisualEffects,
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
            r3_was_down: false,
            reduced_motion: false,
            effects: effects::VisualEffects::default(),
            #[cfg(target_arch = "wasm32")]
            scene: scene::Scene::new(),
        }
    }

    pub fn quality(&self) -> FxQuality {
        self.quality
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn update(&mut self, snapshot: &GameSnapshot, events: u16, buttons: u16) {
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = core_quality.map_or(FxQuality::High, FxQuality::from_core);
            self.last_core_quality = core_quality;
        }

        let select_down = buttons & ferripak::button::SELECT != 0;
        if select_down && !self.select_was_down {
            self.quality = self.quality.next();
        }
        self.select_was_down = select_down;

        let r3_down = buttons & ferripak::button::R3 != 0;
        self.reduced_motion = toggle_on_press(self.reduced_motion, r3_down, self.r3_was_down);
        self.r3_was_down = r3_down;

        self.effects
            .update(events, snapshot, self.quality, self.reduced_motion);
    }

    pub fn draw(
        &mut self,
        snapshot: &GameSnapshot,
        camera: CameraPose,
        camera_mode: crate::fx_audio::camera::CameraMode,
    ) {
        #[cfg(target_arch = "wasm32")]
        self.scene.draw(
            snapshot,
            self.quality,
            self.reduced_motion,
            camera,
            camera_mode,
            &self.effects,
        );

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (snapshot, camera, camera_mode, self.reduced_motion);
            ferripak::gpu::clear([8.0 / 255.0, 12.0 / 255.0, 24.0 / 255.0, 1.0]);
        }
    }
}

impl Default for Visuals {
    fn default() -> Self {
        Self::new()
    }
}
