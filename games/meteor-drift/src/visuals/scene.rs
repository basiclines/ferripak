mod frame;

use crate::gameplay::GameMode;
use crate::visuals::postfx::QualityTier;

pub use frame::{SceneFrame, build};

const ARENA_CONTRACTION_TICKS: u32 = 3_600;
const CAMERA_SETTLE_TICKS: u32 = 90;

pub fn camera_interpolation_enabled(tier: QualityTier, mode: GameMode, wave_tick: u32) -> bool {
    mode == GameMode::Playing
        && (tier != QualityTier::Ultra || wave_tick < ARENA_CONTRACTION_TICKS - CAMERA_SETTLE_TICKS)
}

#[cfg(target_arch = "wasm32")]
mod renderer;
#[cfg(target_arch = "wasm32")]
pub use renderer::Renderer;
