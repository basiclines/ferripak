use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectPlan {
    pub active: QualityTier,
    pub bloom: bool,
    pub reflection: bool,
    pub soft_shadows: bool,
    pub color_grade: bool,
    pub vignette: bool,
    pub bloom_divisor: u8,
    pub point_lights: u8,
    pub particle_limit: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectCapabilities {
    pub quarter_bloom: bool,
    pub half_bloom: bool,
    pub reflection: bool,
    pub ultra_showcase: bool,
}

impl EffectCapabilities {
    pub const fn all_available() -> Self {
        Self {
            quarter_bloom: true,
            half_bloom: true,
            reflection: true,
            ultra_showcase: true,
        }
    }

    pub const fn none() -> Self {
        Self {
            quarter_bloom: false,
            half_bloom: false,
            reflection: false,
            ultra_showcase: false,
        }
    }
}

pub const fn plan(requested: QualityTier, targets_available: bool) -> EffectPlan {
    let capabilities = if targets_available {
        EffectCapabilities::all_available()
    } else {
        EffectCapabilities::none()
    };
    plan_with_capabilities(requested, capabilities)
}

pub const fn plan_with_capabilities(
    requested: QualityTier,
    capabilities: EffectCapabilities,
) -> EffectPlan {
    let active = match requested {
        QualityTier::Ultra
            if capabilities.half_bloom
                && capabilities.reflection
                && capabilities.ultra_showcase =>
        {
            QualityTier::Ultra
        }
        QualityTier::Ultra if capabilities.half_bloom && capabilities.reflection => {
            QualityTier::High
        }
        QualityTier::Ultra | QualityTier::High
            if capabilities.half_bloom && capabilities.reflection =>
        {
            QualityTier::High
        }
        QualityTier::Ultra | QualityTier::High | QualityTier::Medium
            if capabilities.quarter_bloom =>
        {
            QualityTier::Medium
        }
        _ => QualityTier::Low,
    };
    match active {
        QualityTier::Low => EffectPlan {
            active,
            bloom: false,
            reflection: false,
            soft_shadows: false,
            color_grade: false,
            vignette: false,
            bloom_divisor: 0,
            point_lights: 0,
            particle_limit: 6,
        },
        QualityTier::Medium => EffectPlan {
            active,
            bloom: true,
            reflection: false,
            soft_shadows: false,
            color_grade: true,
            vignette: true,
            bloom_divisor: 4,
            point_lights: 0,
            particle_limit: 12,
        },
        QualityTier::High => EffectPlan {
            active,
            bloom: true,
            reflection: true,
            soft_shadows: false,
            color_grade: true,
            vignette: true,
            bloom_divisor: 2,
            point_lights: 4,
            particle_limit: 24,
        },
        QualityTier::Ultra => EffectPlan {
            active,
            bloom: true,
            reflection: true,
            soft_shadows: true,
            color_grade: true,
            vignette: true,
            bloom_divisor: 2,
            point_lights: 4,
            particle_limit: 40,
        },
    }
}
