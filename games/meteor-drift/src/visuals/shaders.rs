#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderProfile {
    Gles2,
    Desktop,
}

pub const PROFILES: [ShaderProfile; 2] = [ShaderProfile::Gles2, ShaderProfile::Desktop];
