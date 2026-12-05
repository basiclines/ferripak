pub mod hud;
pub mod meshes;
pub mod postfx;
pub mod scene;
pub mod shaders;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QualityTier {
    #[default]
    Low,
    Medium,
    High,
    Ultra,
}
