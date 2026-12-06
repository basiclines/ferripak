use crate::gameplay::{
    entities::{CELL_Q8, DOCK_ROW},
    stages::SURGE_DURATION_TICKS,
    CameraMode as GameplayCameraMode, GameMode, GameSnapshot,
};

const BOARD_CENTER: [f32; 2] = [5.0, 6.0];
const MAX_OFFSET: [f32; 2] = [0.55, 0.45];
const SPRING: f32 = 0.18;
const DAMPING: f32 = 0.52;
const DOCK_WIDEN_TICKS: u8 = 30;
const STAGE_CLEAR_SWEEP_RADIANS_PER_TICK: f32 = 0.025;
const STAGE_CLEAR_SWEEP_MAX_OFFSET: f32 = 0.28;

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
    pub wide: bool,
    pub sweep: bool,
    pub motion_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CameraRig {
    focus: [f32; 2],
    velocity: [f32; 2],
    previous_deliveries: Option<u8>,
    dock_widen_ticks: u8,
    sweep_ticks: u16,
    initialized: bool,
}

impl CameraRig {
    pub fn update(
        &mut self,
        core_override: Option<CameraMode>,
        snapshot: &GameSnapshot,
    ) -> CameraFrame {
        let mode = core_override.unwrap_or_else(|| snapshot.session.camera_mode.into());

        let moving = matches!(
            snapshot.session.mode,
            GameMode::Playing | GameMode::StageClear
        );
        let motion_enabled = mode == CameraMode::DynamicChase && moving;
        let sweep = motion_enabled && snapshot.session.mode == GameMode::StageClear;
        if sweep {
            self.sweep_ticks = self.sweep_ticks.wrapping_add(1);
        } else {
            self.sweep_ticks = 0;
        }
        if motion_enabled {
            if self
                .previous_deliveries
                .is_some_and(|previous| snapshot.deliveries > previous)
            {
                self.dock_widen_ticks = DOCK_WIDEN_TICKS;
            } else {
                self.dock_widen_ticks = self.dock_widen_ticks.saturating_sub(1);
            }
            self.previous_deliveries = Some(snapshot.deliveries);
        }

        let dock_approach =
            snapshot.hop_active && snapshot.courier.hop_to_q8.1 >= DOCK_ROW * CELL_Q8;
        let surge = snapshot.stage % 3 == 0 && snapshot.timer_ticks <= SURGE_DURATION_TICKS;
        let wide = motion_enabled && (sweep || dock_approach || self.dock_widen_ticks > 0 || surge);
        let tracking_hop = motion_enabled && snapshot.hop_active && !wide;
        let target = if tracking_hop {
            [
                f32::from(snapshot.courier.current_q8.0) / f32::from(CELL_Q8),
                f32::from(snapshot.courier.current_q8.1) / f32::from(CELL_Q8),
            ]
        } else {
            BOARD_CENTER
        };
        if !self.initialized {
            self.focus = BOARD_CENTER;
            self.initialized = true;
        }
        self.spring_toward(target, motion_enabled);

        if mode == CameraMode::ArcadeOverhead {
            self.focus = BOARD_CENTER;
            self.velocity = [0.0; 2];
        }
        let offset = if sweep {
            [
                (f32::from(self.sweep_ticks) * STAGE_CLEAR_SWEEP_RADIANS_PER_TICK).sin()
                    * STAGE_CLEAR_SWEEP_MAX_OFFSET,
                0.0,
            ]
        } else if motion_enabled && !wide {
            [
                (self.focus[0] - BOARD_CENTER[0]).clamp(-MAX_OFFSET[0], MAX_OFFSET[0]),
                (self.focus[1] - BOARD_CENTER[1]).clamp(-MAX_OFFSET[1], MAX_OFFSET[1]),
            ]
        } else {
            [0.0, 0.0]
        };
        CameraFrame {
            mode,
            focus: self.focus,
            offset,
            bank: if tracking_hop {
                (self.velocity[0] * 0.15).clamp(-0.1, 0.1)
            } else {
                0.0
            },
            wide,
            sweep,
            motion_enabled,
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

impl From<GameplayCameraMode> for CameraMode {
    fn from(mode: GameplayCameraMode) -> Self {
        match mode {
            GameplayCameraMode::ArcadeOverhead => Self::ArcadeOverhead,
            GameplayCameraMode::DynamicChase => Self::DynamicChase,
        }
    }
}

pub const fn toggle(mode: CameraMode) -> CameraMode {
    match mode {
        CameraMode::ArcadeOverhead => CameraMode::DynamicChase,
        CameraMode::DynamicChase => CameraMode::ArcadeOverhead,
    }
}
