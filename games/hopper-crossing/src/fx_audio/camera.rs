use crate::gameplay::{GameSnapshot, GridPosition};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraFrame {
    pub mode: CameraMode,
    pub focus: GridPosition,
}

pub const fn frame(mode: CameraMode, snapshot: &GameSnapshot) -> CameraFrame {
    CameraFrame {
        mode,
        focus: snapshot.courier.position,
    }
}
