use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectPlan {
    pub active: QualityTier,
    pub bloom: bool,
    pub reflection: bool,
    pub soft_shadows: bool,
}

pub const fn plan(requested: QualityTier, targets_available: bool) -> EffectPlan {
    let active = if targets_available {
        requested
    } else {
        QualityTier::Low
    };
    EffectPlan {
        active,
        bloom: matches!(
            active,
            QualityTier::Medium | QualityTier::High | QualityTier::Ultra
        ),
        reflection: matches!(active, QualityTier::High | QualityTier::Ultra),
        soft_shadows: matches!(active, QualityTier::Ultra),
    }
}
