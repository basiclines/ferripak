use ferripak::Quality;

use crate::visuals::postfx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tier {
    Low,
    Medium,
    High,
    Ultra,
}

impl Tier {
    pub(super) fn from_core(quality: Quality) -> Self {
        match quality {
            Quality::Low => Self::Low,
            Quality::Medium => Self::Medium,
            Quality::High => Self::High,
            Quality::Ultra => Self::Ultra,
        }
    }

    pub(super) fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub(super) fn lower(self) -> Option<Self> {
        match self {
            Self::Ultra => Some(Self::High),
            Self::High => Some(Self::Medium),
            Self::Medium => Some(Self::Low),
            Self::Low => None,
        }
    }

    pub(super) fn quality(self) -> postfx::QualityTier {
        match self {
            Self::Low => postfx::QualityTier::Low,
            Self::Medium => postfx::QualityTier::Medium,
            Self::High => postfx::QualityTier::High,
            Self::Ultra => postfx::QualityTier::Ultra,
        }
    }
}
