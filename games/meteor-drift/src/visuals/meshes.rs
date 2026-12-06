use crate::visuals::postfx::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeteorSize {
    Large,
    Medium,
    Small,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshProfile {
    pub subdivisions: u8,
    pub fractured: bool,
    pub seam_bands: u8,
}

pub fn profile(size: MeteorSize, tier: QualityTier) -> MeshProfile {
    let base = match size {
        MeteorSize::Large => 3,
        MeteorSize::Medium => 2,
        MeteorSize::Small => 1,
    };
    let detail = match tier {
        QualityTier::Low => 0,
        QualityTier::Medium => 1,
        QualityTier::High => 2,
        QualityTier::Ultra => 3,
    };
    MeshProfile {
        subdivisions: base + detail,
        fractured: matches!(tier, QualityTier::High | QualityTier::Ultra),
        seam_bands: match tier {
            QualityTier::Low | QualityTier::Medium => 0,
            QualityTier::High => 2,
            QualityTier::Ultra => 4,
        },
    }
}
