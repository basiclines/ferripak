#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityTier {
    Low,
    Medium,
    High,
    Ultra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostFxPlan {
    pub bloom_divisor: Option<u8>,
    pub fog: bool,
    pub lens_glow: bool,
    pub reflection: bool,
    pub contrast_grade: bool,
    pub vignette: bool,
    pub soft_shadows: bool,
    pub dynamic_lights: u8,
}

pub fn plan(tier: QualityTier) -> PostFxPlan {
    match tier {
        QualityTier::Low => PostFxPlan {
            bloom_divisor: None,
            fog: true,
            lens_glow: false,
            reflection: false,
            contrast_grade: false,
            vignette: false,
            soft_shadows: false,
            dynamic_lights: 0,
        },
        QualityTier::Medium => PostFxPlan {
            bloom_divisor: Some(4),
            fog: true,
            lens_glow: false,
            reflection: false,
            contrast_grade: true,
            vignette: true,
            soft_shadows: false,
            dynamic_lights: 1,
        },
        QualityTier::High => PostFxPlan {
            bloom_divisor: Some(2),
            fog: true,
            lens_glow: false,
            reflection: true,
            contrast_grade: true,
            vignette: true,
            soft_shadows: false,
            dynamic_lights: 4,
        },
        QualityTier::Ultra => PostFxPlan {
            bloom_divisor: Some(2),
            fog: true,
            lens_glow: true,
            reflection: true,
            contrast_grade: true,
            vignette: true,
            soft_shadows: true,
            dynamic_lights: 4,
        },
    }
}
