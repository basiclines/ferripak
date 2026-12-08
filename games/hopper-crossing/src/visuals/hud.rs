use crate::gameplay::{GameMode, GameSnapshot};

use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    pub mode: GameMode,
    pub score: u32,
    pub lives: u8,
    pub rewind_charges: u8,
    pub stage_ticks_remaining: u32,
    pub timer_seconds: u16,
    pub stage: u8,
    pub wave: u8,
    pub deliveries: u8,
    pub target_dock: u8,
    pub route_row: i16,
    pub quality_badge: &'static str,
    pub warning: HudWarning,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudWarning {
    #[default]
    None,
    CarrierSubmerging,
    CarrierSubmerged,
    Surge,
}

pub const fn build(snapshot: &GameSnapshot) -> HudFrame {
    build_for(snapshot, QualityTier::High, HudWarning::None)
}

pub const fn build_for(
    snapshot: &GameSnapshot,
    tier: QualityTier,
    warning: HudWarning,
) -> HudFrame {
    HudFrame {
        mode: snapshot.session.mode,
        score: snapshot.score,
        lives: snapshot.courier.lives,
        rewind_charges: snapshot.courier.rewind_charges,
        stage_ticks_remaining: super::super::gameplay::state::STAGE_TICKS
            .saturating_sub(snapshot.stage_ticks),
        timer_seconds: snapshot
            .timer_ticks
            .saturating_add(super::super::gameplay::state::TICKS_PER_SECOND - 1)
            / super::super::gameplay::state::TICKS_PER_SECOND,
        stage: snapshot.stage,
        wave: snapshot.wave,
        deliveries: snapshot.deliveries,
        target_dock: snapshot.target,
        route_row: snapshot.courier.position.y.saturating_add(1),
        quality_badge: match tier {
            QualityTier::Low => "FX LOW",
            QualityTier::Medium => "FX MEDIUM",
            QualityTier::High => "FX HIGH",
            QualityTier::Ultra => "FX ULTRA",
        },
        warning,
    }
}
