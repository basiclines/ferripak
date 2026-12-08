use crate::gameplay::{
    GameEvent, GameEventKind, GameMode, GameSnapshot,
    entities::{Position, UNITS_PER_TILE},
    state::CameraMode as GameplayCameraMode,
};
use std::sync::Mutex;

const BOARD_CENTER: [f32; 2] = [11.0, 10.0];
const MAX_TRACKING_OFFSET: f32 = 1.5;
const SPRING: f32 = 0.18;
const DAMPING: f32 = 0.52;
const HIT_SHAKE_FRAMES: u8 = 10;
const MAX_SHAKE_TILES: f32 = 0.18;
const STAGE_SWEEP_RADIANS_PER_TICK: f32 = 0.025;
const STAGE_SWEEP_MAX_TILES: f32 = 0.28;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreCameraMode {
    Chase,
    Wide,
}

impl From<CoreCameraMode> for CameraMode {
    fn from(mode: CoreCameraMode) -> Self {
        match mode {
            CoreCameraMode::Chase => Self::DynamicChase,
            CoreCameraMode::Wide => Self::ArcadeOverhead,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraIntent {
    pub mode: CameraMode,
    pub focus_x: i32,
    pub focus_y: i32,
    pub bank: f32,
    pub shake: f32,
    pub wide: bool,
    pub sweep: bool,
    pub motion_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CameraRig {
    focus: [f32; 2],
    velocity: [f32; 2],
    shake_frames: u8,
    sweep_ticks: u16,
    initialized: bool,
}

#[derive(Default)]
struct PresentationState {
    rig: CameraRig,
    intent: Option<CameraIntent>,
}

static PRESENTATION: Mutex<PresentationState> = Mutex::new(PresentationState {
    rig: CameraRig {
        focus: [0.0; 2],
        velocity: [0.0; 2],
        shake_frames: 0,
        sweep_ticks: 0,
        initialized: false,
    },
    intent: None,
});

impl CameraRig {
    pub fn update(
        &mut self,
        snapshot: &GameSnapshot,
        preferred_mode: CameraMode,
        core_override: Option<CoreCameraMode>,
        reduced_motion: bool,
        events: &[GameEvent],
    ) -> CameraIntent {
        let mode = core_override.map_or(preferred_mode, Into::into);
        let moving = matches!(snapshot.run.mode, GameMode::Playing | GameMode::StageClear);
        let motion_enabled = mode == CameraMode::DynamicChase && moving && !reduced_motion;
        let sweep = motion_enabled && snapshot.run.mode == GameMode::StageClear;
        if sweep {
            self.sweep_ticks = self.sweep_ticks.saturating_add(1);
        } else {
            self.sweep_ticks = 0;
        }
        if events.iter().any(|event| event.kind == GameEventKind::Hit) && !reduced_motion {
            self.shake_frames = HIT_SHAKE_FRAMES;
        }
        let shake = if motion_enabled && self.shake_frames > 0 {
            let progress = f32::from(self.shake_frames) / f32::from(HIT_SHAKE_FRAMES);
            self.shake_frames -= 1;
            MAX_SHAKE_TILES * progress
        } else {
            self.shake_frames = 0;
            0.0
        };

        if !self.initialized {
            self.focus = BOARD_CENTER;
            self.initialized = true;
        }
        let target = self.target(snapshot, moving);
        self.spring_toward(target, motion_enabled);
        if !motion_enabled {
            self.focus = BOARD_CENTER;
            self.velocity = [0.0; 2];
        }

        let bank = if motion_enabled {
            let (dx, dy) = snapshot.player.heading.delta();
            (self.velocity[0] * dx as f32 + self.velocity[1] * dy as f32).clamp(-0.1, 0.1)
        } else {
            0.0
        };
        let sweep_offset = if sweep {
            (f32::from(self.sweep_ticks) * STAGE_SWEEP_RADIANS_PER_TICK).sin()
                * STAGE_SWEEP_MAX_TILES
        } else {
            0.0
        };
        let focus_x = tile_units(self.focus[0] + sweep_offset);
        let focus_y = tile_units(self.focus[1]);
        CameraIntent {
            mode,
            focus_x,
            focus_y,
            bank,
            shake,
            wide: sweep,
            sweep,
            motion_enabled,
        }
    }

    fn target(&self, snapshot: &GameSnapshot, moving: bool) -> [f32; 2] {
        if !moving {
            return BOARD_CENTER;
        }
        let target = if snapshot.objectives.gate_open {
            snapshot.objectives.gate_position
        } else {
            snapshot.player.position
        };
        let target = tile_position(target);
        [
            BOARD_CENTER[0]
                + (target[0] - BOARD_CENTER[0]).clamp(-MAX_TRACKING_OFFSET, MAX_TRACKING_OFFSET),
            BOARD_CENTER[1]
                + (target[1] - BOARD_CENTER[1]).clamp(-MAX_TRACKING_OFFSET, MAX_TRACKING_OFFSET),
        ]
    }

    fn spring_toward(&mut self, target: [f32; 2], enabled: bool) {
        for axis in 0..2 {
            if enabled {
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
            GameplayCameraMode::Overhead => Self::ArcadeOverhead,
            GameplayCameraMode::Chase => Self::DynamicChase,
        }
    }
}

pub fn prepare(
    snapshot: &GameSnapshot,
    preferred_mode: CameraMode,
    reduced_motion: bool,
    events: &[GameEvent],
) {
    let mut presentation = PRESENTATION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    presentation.intent = Some(presentation.rig.update(
        snapshot,
        preferred_mode,
        core_override(),
        reduced_motion,
        events,
    ));
}

pub fn reset() {
    *PRESENTATION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = PresentationState::default();
}

pub fn intent_for(snapshot: &GameSnapshot) -> CameraIntent {
    if let Some(intent) = PRESENTATION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .intent
    {
        return intent;
    }
    let mode = core_override().map_or_else(
        || match snapshot.run.mode {
            GameMode::Title | GameMode::Attract | GameMode::Paused | GameMode::GameOver => {
                CameraMode::ArcadeOverhead
            }
            GameMode::Playing | GameMode::StageClear => CameraMode::DynamicChase,
        },
        Into::into,
    );
    let focus = if mode == CameraMode::DynamicChase {
        snapshot.player.position
    } else {
        Position::tile(11, 10)
    };
    CameraIntent {
        mode,
        focus_x: focus.x,
        focus_y: focus.y,
        bank: 0.0,
        shake: 0.0,
        wide: false,
        sweep: false,
        motion_enabled: false,
    }
}

fn core_override() -> Option<CoreCameraMode> {
    #[cfg(target_arch = "wasm32")]
    {
        ferripak::camera_mode().map(|mode| match mode {
            ferripak::CameraMode::Chase => CoreCameraMode::Chase,
            ferripak::CameraMode::Wide => CoreCameraMode::Wide,
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

fn tile_position(position: Position) -> [f32; 2] {
    [
        position.x as f32 / UNITS_PER_TILE as f32,
        position.y as f32 / UNITS_PER_TILE as f32,
    ]
}

fn tile_units(tiles: f32) -> i32 {
    (tiles * UNITS_PER_TILE as f32).round() as i32
}

pub const fn toggle(mode: CameraMode) -> CameraMode {
    match mode {
        CameraMode::ArcadeOverhead => CameraMode::DynamicChase,
        CameraMode::DynamicChase => CameraMode::ArcadeOverhead,
    }
}

pub fn mode_for_input(
    preferred_mode: CameraMode,
    toggle_pressed: bool,
    core_override: Option<CoreCameraMode>,
) -> CameraMode {
    core_override.map_or_else(
        || {
            if toggle_pressed {
                toggle(preferred_mode)
            } else {
                preferred_mode
            }
        },
        Into::into,
    )
}
