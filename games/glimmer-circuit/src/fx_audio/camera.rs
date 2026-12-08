use crate::gameplay::{GameMode, GameSnapshot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraIntent {
    pub mode: CameraMode,
    pub focus_x: i32,
    pub focus_y: i32,
}

pub const fn intent_for(snapshot: &GameSnapshot) -> CameraIntent {
    CameraIntent {
        mode: if matches!(snapshot.mode, GameMode::Attract) {
            CameraMode::ArcadeOverhead
        } else {
            CameraMode::DynamicChase
        },
        focus_x: snapshot.player_position.x,
        focus_y: snapshot.player_position.y,
    }
}
