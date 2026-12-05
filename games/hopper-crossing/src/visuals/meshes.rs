use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryStyle {
    Faceted,
    Beveled,
    Layered,
    Showcase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshPlan {
    pub courier_style: GeometryStyle,
    pub vehicle_style: GeometryStyle,
    pub carrier_style: GeometryStyle,
    pub courier_parts: u8,
    pub vehicle_parts: u8,
    pub carrier_parts: u8,
    pub dock_parts: u8,
    pub splash_cubes: u8,
    pub trail_segments: u8,
    pub rounded_edges: u8,
}

pub const fn plan(tier: QualityTier) -> MeshPlan {
    match tier {
        QualityTier::Low => MeshPlan {
            courier_style: GeometryStyle::Faceted,
            vehicle_style: GeometryStyle::Faceted,
            carrier_style: GeometryStyle::Faceted,
            courier_parts: 1,
            vehicle_parts: 1,
            carrier_parts: 1,
            dock_parts: 1,
            splash_cubes: 6,
            trail_segments: 0,
            rounded_edges: 0,
        },
        QualityTier::Medium => MeshPlan {
            courier_style: GeometryStyle::Beveled,
            vehicle_style: GeometryStyle::Layered,
            carrier_style: GeometryStyle::Layered,
            courier_parts: 3,
            vehicle_parts: 3,
            carrier_parts: 2,
            dock_parts: 2,
            splash_cubes: 24,
            trail_segments: 12,
            rounded_edges: 1,
        },
        QualityTier::High => MeshPlan {
            courier_style: GeometryStyle::Beveled,
            vehicle_style: GeometryStyle::Layered,
            carrier_style: GeometryStyle::Showcase,
            courier_parts: 3,
            vehicle_parts: 3,
            carrier_parts: 3,
            dock_parts: 3,
            splash_cubes: 24,
            trail_segments: 24,
            rounded_edges: 2,
        },
        QualityTier::Ultra => MeshPlan {
            courier_style: GeometryStyle::Showcase,
            vehicle_style: GeometryStyle::Showcase,
            carrier_style: GeometryStyle::Showcase,
            courier_parts: 8,
            vehicle_parts: 8,
            carrier_parts: 6,
            dock_parts: 6,
            splash_cubes: 40,
            trail_segments: 24,
            rounded_edges: 4,
        },
    }
}
