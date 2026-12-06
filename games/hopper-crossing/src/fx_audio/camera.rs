use crate::gameplay::{
    GameMode, GameSnapshot,
    entities::{CELL_Q8, DOCK_ROW},
    stages::SURGE_DURATION_TICKS,
};

const BOARD_CENTER: [f32; 2] = [5.0, 6.0];
const MAX_OFFSET: [f32; 2] = [0.55, 0.45];
const SPRING: f32 = 0.18;
const DAMPING: f32 = 0.52;
const DOCK_WIDEN_TICKS: u8 = 30;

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
    mode: CameraMode,
    previous_x: bool,
    focus: [f32; 2],
    velocity: [f32; 2],
    previous_deliveries: Option<u8>,
    dock_widen_ticks: u8,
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

        let moving = matches!(
            snapshot.session.mode,
            GameMode::Playing | GameMode::StageClear
        );
        let sweep = snapshot.session.mode == GameMode::StageClear;
        if self
            .previous_deliveries
            .is_some_and(|previous| snapshot.deliveries > previous)
        {
            self.dock_widen_ticks = DOCK_WIDEN_TICKS;
        } else {
            self.dock_widen_ticks = self.dock_widen_ticks.saturating_sub(1);
        }
        self.previous_deliveries = Some(snapshot.deliveries);

        let dock_approach =
            snapshot.hop_active && snapshot.courier.hop_to_q8.1 >= DOCK_ROW * CELL_Q8;
        let surge = snapshot.stage % 3 == 0 && snapshot.timer_ticks <= SURGE_DURATION_TICKS;
        let wide = self.mode == CameraMode::DynamicChase
            && (sweep || dock_approach || self.dock_widen_ticks > 0 || surge);
        let tracking_hop =
            self.mode == CameraMode::DynamicChase && moving && snapshot.hop_active && !wide;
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
        self.spring_toward(target, moving);

        if self.mode == CameraMode::ArcadeOverhead {
            self.focus = BOARD_CENTER;
            self.velocity = [0.0; 2];
        }
        let offset = if self.mode == CameraMode::DynamicChase && moving && !wide {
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
            bank: if self.mode == CameraMode::DynamicChase && moving && snapshot.hop_active && !wide
            {
                (self.velocity[0] * 0.15).clamp(-0.1, 0.1)
            } else {
                0.0
            },
            wide,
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
