use ferripak::{CameraMode as CoreCameraMode, button};

use crate::gameplay::{
    GameSnapshot,
    entities::{GameEvent, Gravity},
};

const SPRING: f32 = 0.12;
const DAMPING: f32 = 0.76;
const SHAKE_FRAMES: u8 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    Arcade,
    Showcase,
}

impl CameraMode {
    pub const fn from_core(mode: CoreCameraMode) -> Self {
        match mode {
            CoreCameraMode::Wide => Self::Arcade,
            CoreCameraMode::Chase => Self::Showcase,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Arcade => "ARCADE",
            Self::Showcase => "SHOWCASE",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Arcade => Self::Showcase,
            Self::Showcase => Self::Arcade,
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

#[derive(Clone, Copy, Debug)]
pub struct CameraRig {
    mode: CameraMode,
    local_mode: CameraMode,
    pose: CameraPose,
    position: [f32; 3],
    target: [f32; 3],
    position_velocity: [f32; 3],
    target_velocity: [f32; 3],
    shake_frames: u8,
    sweep_frames: u8,
    l3_was_down: bool,
}

impl CameraRig {
    pub const fn new() -> Self {
        Self {
            mode: CameraMode::Arcade,
            local_mode: CameraMode::Arcade,
            pose: CameraPose {
                position: [14.0, 20.0, 23.0],
                target: [0.0, 7.2, 0.0],
                up: [0.0, 1.0, 0.0],
                fovy: 43.0,
            },
            position: [14.0, 20.0, 23.0],
            target: [0.0, 7.2, 0.0],
            position_velocity: [0.0; 3],
            target_velocity: [0.0; 3],
            shake_frames: 0,
            sweep_frames: 0,
            l3_was_down: false,
        }
    }

    pub fn mode(&self) -> CameraMode {
        self.mode
    }

    pub fn update(
        &mut self,
        snapshot: &GameSnapshot,
        events: u16,
        buttons: u16,
        core_mode: Option<CoreCameraMode>,
        reduced_motion: bool,
    ) -> CameraPose {
        let l3_down = buttons & button::L3 != 0;
        if l3_down && !self.l3_was_down {
            self.local_mode = self.local_mode.next();
        }
        self.l3_was_down = l3_down;
        self.mode = core_mode.map_or(self.local_mode, CameraMode::from_core);

        if !reduced_motion {
            if events
                & (GameEvent::HardDrop.flag()
                    | GameEvent::Locked.flag()
                    | GameEvent::Shockwave.flag()
                    | GameEvent::LayerCleared.flag())
                != 0
            {
                self.shake_frames = SHAKE_FRAMES;
            }
            if events & GameEvent::StageAdvanced.flag() != 0 {
                self.sweep_frames = 24;
            }
        } else {
            self.shake_frames = 0;
            self.sweep_frames = 0;
        }

        let (goal_position, goal_target) = self.destination(snapshot);
        spring(
            &mut self.position,
            &mut self.position_velocity,
            goal_position,
        );
        spring(&mut self.target, &mut self.target_velocity, goal_target);

        let mut position = self.position;
        let mut target = self.target;
        if self.mode == CameraMode::Showcase && !reduced_motion {
            let sway = (snapshot.frame as f32 * 0.035).sin() * 0.24;
            position[0] += sway;
            position[2] -= sway * 0.35;
        }
        let bank = (self.position_velocity[0] * 0.025).clamp(-0.035, 0.035);
        let up = banked_up(position, target, bank);
        if self.shake_frames > 0 {
            let strength = self.shake_frames as f32 / SHAKE_FRAMES as f32;
            let wave = if snapshot.frame & 1 == 0 { 1.0 } else { -1.0 };
            let [dx, _, dz] = snapshot.gravity.delta().components();
            position[0] += dx as f32 * strength * wave * 0.18;
            position[2] += dz as f32 * strength * wave * 0.18;
            self.shake_frames -= 1;
        }
        if self.sweep_frames > 0 {
            let phase = (24 - self.sweep_frames) as f32 / 24.0;
            let sweep = (phase * std::f32::consts::PI).sin() * 0.65;
            position[0] += sweep;
            target[2] += sweep * 0.25;
            self.sweep_frames -= 1;
        }
        self.pose = CameraPose {
            position,
            target,
            up,
            fovy: if self.mode == CameraMode::Showcase {
                39.0
            } else {
                43.0
            },
        };
        self.pose
    }

    fn destination(&self, snapshot: &GameSnapshot) -> ([f32; 3], [f32; 3]) {
        let center = snapshot.active.map_or([0.0, 7.2, 0.0], |piece| {
            [
                piece.anchor.x as f32 - 3.5,
                piece.anchor.y as f32 + 0.5,
                piece.anchor.z as f32 - 3.5,
            ]
        });
        match self.mode {
            CameraMode::Arcade => ([14.0, 20.0, 23.0], [0.0, 7.2, 0.0]),
            CameraMode::Showcase => {
                let position = match snapshot.gravity {
                    Gravity::PositiveX => [-15.5, 17.0, 14.0],
                    Gravity::PositiveZ => [14.0, 17.0, -15.5],
                    Gravity::NegativeX => [15.5, 17.0, 14.0],
                    Gravity::NegativeZ => [-14.0, 17.0, 15.5],
                };
                let target = [
                    center[0] * 0.18,
                    7.2 + (center[1] - 7.2) * 0.12,
                    center[2] * 0.18,
                ];
                (position, target)
            }
        }
    }

    pub fn shake_frames(&self) -> u8 {
        self.shake_frames
    }

    pub fn sweep_frames(&self) -> u8 {
        self.sweep_frames
    }

    pub fn pose(&self) -> CameraPose {
        self.pose
    }
}

impl Default for CameraRig {
    fn default() -> Self {
        Self::new()
    }
}

fn spring(value: &mut [f32; 3], velocity: &mut [f32; 3], target: [f32; 3]) {
    for axis in 0..3 {
        velocity[axis] = (velocity[axis] + (target[axis] - value[axis]) * SPRING) * DAMPING;
        value[axis] += velocity[axis];
    }
}

fn banked_up(position: [f32; 3], target: [f32; 3], bank: f32) -> [f32; 3] {
    let forward = normalize([
        target[0] - position[0],
        target[1] - position[1],
        target[2] - position[2],
    ]);
    let right = normalize([forward[2], 0.0, -forward[0]]);
    [right[0] * bank.sin(), bank.cos(), right[2] * bank.sin()]
}

fn normalize(vector: [f32; 3]) -> [f32; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2])
        .sqrt()
        .max(0.001);
    [vector[0] / length, vector[1] / length, vector[2] / length]
}
