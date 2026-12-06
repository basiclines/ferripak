use crate::gameplay::Skiff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraPlan {
    pub target: (i32, i32),
    pub perspective: bool,
    pub look_ahead: i32,
}

pub fn plan(mode: CameraMode, skiff: &Skiff) -> CameraPlan {
    match mode {
        CameraMode::ArcadeOverhead => CameraPlan {
            target: (0, 0),
            perspective: false,
            look_ahead: 0,
        },
        CameraMode::DynamicChase => CameraPlan {
            target: (skiff.x, skiff.y),
            perspective: true,
            look_ahead: 1,
        },
    }
}
