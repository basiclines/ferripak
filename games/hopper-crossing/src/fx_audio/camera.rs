use crate::gameplay::{GameMode, GameSnapshot};

const BOARD_CENTER: [f32; 2] = [5.0, 6.0];
const MAX_OFFSET: [f32; 2] = [0.55, 0.45];
const SPRING: f32 = 0.18;
const DAMPING: f32 = 0.52;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraFrame {
    pub mode: CameraMode,
    pub focus: [f32; 2],
    pub offset: [f32; 2],
    pub bank: f32,
    pub sweep: bool,
    pub motion_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CameraRig {
    mode: CameraMode,
    previous_x: bool,
    focus: [f32; 2],
    velocity: [f32; 2],
    initialized: bool,
}

impl CameraRig {
    pub fn update(
        &mut self,
        core_override: Option<CameraMode>,
        x_held: bool,
        snapshot: &GameSnapshot,
    ) -> CameraFrame {
        if let Some(mode) = core_override {
            self.mode = mode;
        } else if x_held && !self.previous_x {
            self.mode = toggle(self.mode);
        }
        self.previous_x = x_held;

        let moving = !matches!(snapshot.mode, GameMode::Attract | GameMode::Paused);
        let sweep = snapshot.mode == GameMode::StageClear;
        let target = if self.mode == CameraMode::DynamicChase && moving && !sweep {
            [
                f32::from(snapshot.courier.position.x),
                f32::from(snapshot.courier.position.y),
            ]
        } else {
            BOARD_CENTER
        };
        if !self.initialized {
            self.focus = BOARD_CENTER;
            self.initialized = true;
        }
        self.spring_toward(target, moving);

        let offset = if self.mode == CameraMode::DynamicChase && moving {
            [
                (self.focus[0] - BOARD_CENTER[0]).clamp(-MAX_OFFSET[0], MAX_OFFSET[0]),
                (self.focus[1] - BOARD_CENTER[1]).clamp(-MAX_OFFSET[1], MAX_OFFSET[1]),
            ]
        } else {
            [0.0, 0.0]
        };
        CameraFrame {
            mode: self.mode,
            focus: self.focus,
            offset,
            bank: if moving {
                (self.velocity[0] * 0.15).clamp(-0.1, 0.1)
            } else {
                0.0
            },
            sweep,
            motion_enabled: moving,
        }
    }

    fn spring_toward(&mut self, target: [f32; 2], moving: bool) {
        for axis in 0..2 {
            if moving {
                self.velocity[axis] +=
                    (target[axis] - self.focus[axis]) * SPRING - self.velocity[axis] * DAMPING;
                self.focus[axis] += self.velocity[axis];
            } else {
                self.velocity[axis] = 0.0;
                self.focus[axis] = target[axis];
            }
        }
    }
}

pub const fn toggle(mode: CameraMode) -> CameraMode {
    match mode {
        CameraMode::ArcadeOverhead => CameraMode::DynamicChase,
        CameraMode::DynamicChase => CameraMode::ArcadeOverhead,
    }
}
