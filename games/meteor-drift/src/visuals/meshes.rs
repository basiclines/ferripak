use crate::visuals::postfx::QualityTier;

#[derive(Debug, PartialEq)]
pub struct MeteorGeometry {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub texcoords: Vec<f32>,
}

impl MeteorGeometry {
    pub fn triangle_count(&self) -> usize {
        self.positions.len() / 9
    }
}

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

pub fn triangle_count(profile: MeshProfile, tier: QualityTier) -> usize {
    let (base, origin, step, maximum) = match tier {
        QualityTier::Low => (8, 1, 2, 12),
        QualityTier::Medium => (20, 2, 4, 32),
        QualityTier::High => (40, 3, 12, 64),
        QualityTier::Ultra => (64, 4, 16, 96),
    };
    (base + usize::from(profile.subdivisions.saturating_sub(origin)) * step).min(maximum)
}

pub fn cache_index(profile: MeshProfile, tier: QualityTier) -> usize {
    let (tier_index, largest_subdivision): (usize, u8) = match tier {
        QualityTier::Low => (0, 3),
        QualityTier::Medium => (1, 4),
        QualityTier::High => (2, 5),
        QualityTier::Ultra => (3, 6),
    };
    tier_index * 3 + usize::from(largest_subdivision.saturating_sub(profile.subdivisions)).min(2)
}

pub fn geometry(profile: MeshProfile, tier: QualityTier) -> MeteorGeometry {
    let target = triangle_count(profile, tier);
    let bands = match tier {
        QualityTier::Low => 1,
        QualityTier::Medium => 2,
        QualityTier::High | QualityTier::Ultra => 3,
    };
    let slices = target / if bands == 1 { 2 } else { 2 * (bands - 1) };
    let mut result = MeteorGeometry {
        positions: Vec::with_capacity(target * 9),
        normals: Vec::with_capacity(target * 9),
        texcoords: Vec::with_capacity(target * 6),
    };
    let mut face_index = 0;
    for band in 0..bands {
        let upper_latitude = if bands == 1 {
            0.0
        } else {
            std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * band as f32 / bands as f32
        };
        let lower_latitude = if bands == 1 {
            0.0
        } else {
            std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * (band + 1) as f32 / bands as f32
        };
        for slice in 0..slices {
            let a = std::f32::consts::TAU * slice as f32 / slices as f32;
            let b = std::f32::consts::TAU * (slice + 1) as f32 / slices as f32;
            let upper = sphere_point(upper_latitude, a);
            let upper_next = sphere_point(upper_latitude, b);
            let lower = sphere_point(lower_latitude, a);
            let lower_next = sphere_point(lower_latitude, b);
            if bands == 1 {
                append_face(
                    &mut result,
                    [[0.0, 1.0, 0.0], lower_next, lower],
                    profile,
                    face_index,
                );
                append_face(
                    &mut result,
                    [upper, upper_next, [0.0, -1.0, 0.0]],
                    profile,
                    face_index + 1,
                );
                face_index += 2;
            } else if band == 0 {
                append_face(
                    &mut result,
                    [[0.0, 1.0, 0.0], lower_next, lower],
                    profile,
                    face_index,
                );
                face_index += 1;
            } else if band + 1 == bands {
                append_face(
                    &mut result,
                    [upper, upper_next, [0.0, -1.0, 0.0]],
                    profile,
                    face_index,
                );
                face_index += 1;
            } else {
                append_face(&mut result, [upper, lower, lower_next], profile, face_index);
                append_face(
                    &mut result,
                    [upper, lower_next, upper_next],
                    profile,
                    face_index + 1,
                );
                face_index += 2;
            }
        }
    }
    result
}

fn sphere_point(latitude: f32, longitude: f32) -> [f32; 3] {
    let radius = latitude.cos();
    [
        radius * longitude.cos(),
        latitude.sin(),
        radius * longitude.sin(),
    ]
}

fn append_face(
    result: &mut MeteorGeometry,
    mut face: [[f32; 3]; 3],
    profile: MeshProfile,
    index: usize,
) {
    orient_outward(&mut face);
    let normal = normalize(cross(sub(face[1], face[0]), sub(face[2], face[0])));
    let deformation = if profile.fractured {
        let seed = index as f32 * 12.9898 + f32::from(profile.subdivisions) * 78.233;
        1.0 + seed.sin() * 0.035
    } else {
        1.0
    };
    for vertex in face {
        let position = scale(normalize(vertex), 0.5 * deformation);
        result.positions.extend_from_slice(&position);
        result.normals.extend_from_slice(&normal);
        let u = 0.5 + position[2].atan2(position[0]) / std::f32::consts::TAU;
        let v = 0.5 - position[1].asin() / std::f32::consts::PI;
        result.texcoords.extend_from_slice(&[u, v]);
    }
}

fn orient_outward(face: &mut [[f32; 3]; 3]) {
    if dot(cross(sub(face[1], face[0]), sub(face[2], face[0])), face[0]) < 0.0 {
        face.swap(1, 2);
    }
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = dot(value, value).sqrt().max(f32::EPSILON);
    scale(value, 1.0 / length)
}

fn scale(value: [f32; 3], factor: f32) -> [f32; 3] {
    [value[0] * factor, value[1] * factor, value[2] * factor]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
