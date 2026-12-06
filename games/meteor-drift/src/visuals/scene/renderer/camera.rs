use raylib::*;

use crate::fx_audio::camera::{self, CameraMode};
use crate::gameplay::{GameMode, GameSnapshot};

use super::{CAMERA_ORTHOGRAPHIC, Renderer, Tier, UP, world};

#[derive(Clone, Copy)]
struct Pose {
    position: [f32; 3],
    target: [f32; 3],
    fovy: f32,
    perspective: bool,
}

pub(super) struct CameraRig {
    mode: CameraMode,
    current: Option<Pose>,
}

impl CameraRig {
    pub(super) fn new() -> Self {
        Self {
            mode: CameraMode::ArcadeOverhead,
            current: None,
        }
    }

    pub(super) fn toggle(&mut self) {
        self.mode = match self.mode {
            CameraMode::ArcadeOverhead => CameraMode::DynamicChase,
            CameraMode::DynamicChase => CameraMode::ArcadeOverhead,
        };
    }

    fn camera(&mut self, snapshot: &GameSnapshot, tier: Tier) -> Camera3D {
        let mode = if snapshot.mode == GameMode::Playing {
            self.mode
        } else {
            CameraMode::ArcadeOverhead
        };
        let plan = camera::plan(mode, &snapshot.skiff);
        let target_x = world(plan.target.0);
        let target_z = world(plan.target.1);
        let look_ahead = (plan.look_ahead as f32).clamp(0.0, 1.5);
        let heading = f32::from(snapshot.skiff.heading) / 65_536.0 * std::f32::consts::TAU;
        let target = [
            target_x + heading.cos() * look_ahead,
            0.0,
            target_z + heading.sin() * look_ahead,
        ];
        let desired = if plan.perspective {
            Pose {
                position: [target[0], 20.0, target[2] + 28.0],
                target,
                fovy: 38.0,
                perspective: true,
            }
        } else {
            Pose {
                position: [0.0, 48.0, 0.0],
                target: [0.0; 3],
                fovy: 48.0,
                perspective: false,
            }
        };
        // StageClear is the documented 90-tick interval; its snapshot mode is the
        // presentation-safe boundary for disabling the angled showcase transition.
        let settle = snapshot.mode != GameMode::Playing;
        let pose = if settle {
            desired
        } else if let Some(current) = self.current {
            let amount = if tier == Tier::Ultra { 0.025 } else { 0.12 };
            interpolate(current, desired, amount)
        } else {
            desired
        };
        self.current = Some(pose);
        Camera3D {
            position: vec3(pose.position[0], pose.position[1], pose.position[2]),
            target: vec3(pose.target[0], pose.target[1], pose.target[2]),
            up: if pose.perspective {
                UP
            } else {
                vec3(0.0, 0.0, -1.0)
            },
            fovy: pose.fovy,
            projection: if pose.perspective {
                CAMERA_PERSPECTIVE
            } else {
                CAMERA_ORTHOGRAPHIC
            },
        }
    }
}

fn interpolate(from: Pose, to: Pose, amount: f32) -> Pose {
    let blend = |a: f32, b: f32| a + (b - a) * amount;
    Pose {
        position: std::array::from_fn(|i| blend(from.position[i], to.position[i])),
        target: std::array::from_fn(|i| blend(from.target[i], to.target[i])),
        fovy: blend(from.fovy, to.fovy),
        perspective: to.perspective,
    }
}

impl Renderer {
    pub(super) fn camera(&mut self, snapshot: &GameSnapshot) -> Camera3D {
        self.presentation
            .camera
            .camera(snapshot, self.presentation.tier)
    }
}
