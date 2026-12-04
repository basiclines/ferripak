#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ArcadeTrench,
    DynamicChase,
    Cockpit,
}

impl CameraMode {
    pub const fn next(self) -> Self {
        match self {
            Self::ArcadeTrench => Self::DynamicChase,
            Self::DynamicChase => Self::Cockpit,
            Self::Cockpit => Self::ArcadeTrench,
        }
    }
}
