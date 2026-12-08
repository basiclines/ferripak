use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostFxPlan {
    pub bloom: bool,
    pub reflection: bool,
    pub soft_contact_shadows: bool,
}

pub const fn plan_for(tier: QualityTier) -> PostFxPlan {
    match tier {
        QualityTier::Low => PostFxPlan {
            bloom: false,
            reflection: false,
            soft_contact_shadows: false,
        },
        QualityTier::Medium => PostFxPlan {
            bloom: true,
            reflection: false,
            soft_contact_shadows: false,
        },
        QualityTier::High => PostFxPlan {
            bloom: true,
            reflection: true,
            soft_contact_shadows: false,
        },
        QualityTier::Ultra => PostFxPlan {
            bloom: true,
            reflection: true,
            soft_contact_shadows: true,
        },
    }
}
