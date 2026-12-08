pub mod hud;
pub mod meshes;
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

pub struct Visuals {
    scene: scene::Scene,
}

impl Visuals {
    pub fn new() -> Self {
        Self {
            scene: scene::Scene::new(),
        }
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        self.scene.draw(snapshot);
    }
}

impl Default for Visuals {
    fn default() -> Self {
        Self::new()
    }
}
