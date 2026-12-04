use crate::gameplay::{GameEvent, GameEventKind, GameSnapshot};

const CAMERA_STIFFNESS: f32 = 0.12;
const CAMERA_DAMPING: f32 = 0.72;
const MAX_SHAKE: f32 = 0.18;
const SHAKE_DECAY: f32 = 0.82;
const STAGE_SWEEP_TICKS: u8 = 24;
const MAX_FOLLOW_OFFSET: f32 = 0.5;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fovy: f32,
}

impl Default for CameraPose {
    fn default() -> Self {
        Self {
            position: [0.0, 20.0, -29.0],
            target: [0.0, 0.0, 2.0],
            up: [0.0, 1.0, 0.0],
            fovy: 44.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Spring {
    position: [f32; 3],
    velocity: [f32; 3],
}

impl Spring {
    fn snap(&mut self, position: [f32; 3]) {
        self.position = position;
        self.velocity = [0.0; 3];
    }

    fn step(&mut self, target: [f32; 3]) {
        for (axis, destination) in target.into_iter().enumerate() {
            self.velocity[axis] += (destination - self.position[axis]) * CAMERA_STIFFNESS;
            self.velocity[axis] *= CAMERA_DAMPING;
            self.position[axis] += self.velocity[axis];
        }
    }
}

pub struct CameraRig {
    mode: CameraMode,
    position: Spring,
    target: Spring,
    pose: CameraPose,
    shake: f32,
    sweep_ticks: u8,
}

impl CameraRig {
    pub fn new(snapshot: &GameSnapshot) -> Self {
        let pose = desired_pose(CameraMode::ArcadeTrench, snapshot, 0);
        let mut position = Spring::default();
        let mut target = Spring::default();
        position.snap(pose.position);
        target.snap(pose.target);
        Self {
            mode: CameraMode::ArcadeTrench,
            position,
            target,
            pose,
            shake: 0.0,
            sweep_ticks: 0,
        }
    }

    pub fn mode(&self) -> CameraMode {
        self.mode
    }

    pub fn pose(&self) -> CameraPose {
        self.pose
    }

    pub fn cycle_mode(&mut self) -> CameraMode {
        self.mode = self.mode.next();
        self.mode
    }

    pub fn set_mode(&mut self, mode: CameraMode) {
        self.mode = mode;
    }

    pub fn reset(&mut self, snapshot: &GameSnapshot) {
        self.mode = CameraMode::ArcadeTrench;
        self.shake = 0.0;
        self.sweep_ticks = 0;
        self.pose = desired_pose(self.mode, snapshot, 0);
        self.position.snap(self.pose.position);
        self.target.snap(self.pose.target);
    }

    pub fn update(
        &mut self,
        snapshot: &GameSnapshot,
        events: &[GameEvent],
        toggle_mode: bool,
        reduced_motion: bool,
    ) -> CameraPose {
        if toggle_mode {
            self.cycle_mode();
        }
        self.apply_events(events);
        let sweep = self.sweep_ticks;
        let desired = desired_pose(self.mode, snapshot, sweep);
        self.position.step(desired.position);
        self.target.step(desired.target);
        self.sweep_ticks = self.sweep_ticks.saturating_sub(1);

        if reduced_motion || self.mode == CameraMode::Cockpit {
            self.shake = 0.0;
        }
        let shake = self.shake;
        let x_jitter = deterministic_wave(snapshot.tick, 0.73);
        let y_jitter = deterministic_wave(snapshot.tick, 1.19);
        self.pose = CameraPose {
            position: [
                self.position.position[0] + shake * x_jitter,
                self.position.position[1] + shake * y_jitter,
                self.position.position[2],
            ],
            target: self.target.position,
            up: desired.up,
            fovy: desired.fovy,
        };
        self.shake *= SHAKE_DECAY;
        self.pose
    }

    fn apply_events(&mut self, events: &[GameEvent]) {
        for event in events {
            match event.kind {
                GameEventKind::Damaged => self.shake = MAX_SHAKE,
                GameEventKind::EnemyKilled | GameEventKind::BeamKilled => {
                    self.shake = self.shake.max(0.06)
                }
                GameEventKind::StageCleared => self.sweep_ticks = STAGE_SWEEP_TICKS,
                _ => {}
            }
        }
    }
}

fn desired_pose(mode: CameraMode, snapshot: &GameSnapshot, sweep_ticks: u8) -> CameraPose {
    let player_x = snapshot.player.interceptor_x_q16 as f32 / 65_536.0;
    let velocity = snapshot.player.interceptor_velocity_q16 as f32 / 65_536.0;
    let sweep_phase =
        (STAGE_SWEEP_TICKS.saturating_sub(sweep_ticks)) as f32 / STAGE_SWEEP_TICKS as f32;
    let sweep = if sweep_ticks == 0 {
        0.0
    } else {
        (sweep_phase * core::f32::consts::PI).sin() * 0.9
    };
    match mode {
        CameraMode::ArcadeTrench => CameraPose {
            target: [sweep, 0.0, 2.0],
            ..CameraPose::default()
        },
        CameraMode::DynamicChase => CameraPose {
            position: [
                (player_x * 0.36 - velocity * 1.4).clamp(-MAX_FOLLOW_OFFSET, MAX_FOLLOW_OFFSET),
                15.0,
                -22.0,
            ],
            target: [(player_x * 0.72 + sweep).clamp(-8.0, 8.0), 0.0, 2.5],
            up: [(velocity * -0.35).clamp(-0.08, 0.08), 1.0, 0.0],
            fovy: 48.0,
        },
        CameraMode::Cockpit => CameraPose {
            position: [player_x.clamp(-7.0, 7.0), 1.45, -8.7],
            target: [(player_x + velocity * 5.0).clamp(-8.0, 8.0), 1.4, 3.0],
            up: [0.0, 1.0, 0.0],
            fovy: 66.0,
        },
    }
}

fn deterministic_wave(tick: u32, frequency: f32) -> f32 {
    ((tick as f32 * frequency).sin() * 0.7 + (tick as f32 * frequency * 0.37).cos() * 0.3)
        .clamp(-1.0, 1.0)
}
