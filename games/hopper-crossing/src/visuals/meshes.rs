use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshPlan {
    pub courier_parts: u8,
    pub vehicle_parts: u8,
    pub splash_cubes: u8,
}

pub const fn plan(tier: QualityTier) -> MeshPlan {
    match tier {
        QualityTier::Low => MeshPlan {
            courier_parts: 1,
            vehicle_parts: 1,
            splash_cubes: 6,
        },
        QualityTier::Medium | QualityTier::High => MeshPlan {
            courier_parts: 3,
            vehicle_parts: 3,
            splash_cubes: 24,
        },
        QualityTier::Ultra => MeshPlan {
            courier_parts: 8,
            vehicle_parts: 8,
            splash_cubes: 40,
        },
    }
}
