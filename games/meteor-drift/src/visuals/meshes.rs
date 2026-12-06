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
}

pub fn profile(size: MeteorSize, high_detail: bool) -> MeshProfile {
    let subdivisions = match size {
        MeteorSize::Large => 3,
        MeteorSize::Medium => 2,
        MeteorSize::Small => 1,
    };
    MeshProfile {
        subdivisions: subdivisions + u8::from(high_detail),
        fractured: high_detail,
    }
}
