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
}

pub fn plan(tier: QualityTier) -> PostFxPlan {
    match tier {
        QualityTier::Low => PostFxPlan {
            bloom_divisor: None,
            fog: false,
            lens_glow: false,
        },
        QualityTier::Medium => PostFxPlan {
            bloom_divisor: Some(4),
            fog: true,
            lens_glow: false,
        },
        QualityTier::High => PostFxPlan {
            bloom_divisor: Some(2),
            fog: true,
            lens_glow: false,
        },
        QualityTier::Ultra => PostFxPlan {
            bloom_divisor: Some(2),
            fog: true,
            lens_glow: true,
        },
    }
}
