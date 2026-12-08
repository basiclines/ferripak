pub mod environment;
pub mod hud;
pub mod meshes;
pub mod postfx;
#[cfg(target_arch = "wasm32")]
mod renderer;
pub mod scene;
pub mod shaders;
pub mod traffic;

#[cfg(target_arch = "wasm32")]
pub use renderer::Renderer;
pub use scene::CameraPresentation;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum QualityTier {
    #[default]
    Low,
    Medium,
    High,
    Ultra,
}
