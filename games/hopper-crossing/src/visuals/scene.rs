use crate::gameplay::GameSnapshot;

use super::{QualityTier, hud::HudFrame, postfx::EffectPlan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneFrame {
    pub tick: u32,
    pub hud: HudFrame,
    pub effects: EffectPlan,
}

pub fn build_frame(snapshot: &GameSnapshot, requested: QualityTier) -> SceneFrame {
    SceneFrame {
        tick: snapshot.tick,
        hud: super::hud::build(snapshot),
        effects: super::postfx::plan(requested, true),
    }
}
