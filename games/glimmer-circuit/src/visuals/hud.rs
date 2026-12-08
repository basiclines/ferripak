use crate::{gameplay::GameSnapshot, visuals::QualityTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudModel {
    pub stage: u8,
    pub wave: u8,
    pub score: u32,
    pub hearts: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub quality_tier: QualityTier,
}

pub const fn from_snapshot(snapshot: &GameSnapshot, quality_tier: QualityTier) -> HudModel {
    HudModel {
        stage: snapshot.run.stage,
        wave: snapshot.run.wave,
        score: snapshot.run.score,
        hearts: snapshot.player.hearts,
        dew_lights: snapshot.objectives.dew_lights,
        gate_charge: snapshot.objectives.gate_charge,
        quality_tier,
    }
}
