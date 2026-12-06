use raylib::*;

use crate::fx_audio::camera;
use crate::gameplay::GameSnapshot;

use super::{CAMERA_ORTHOGRAPHIC, Renderer, Tier, world};

#[derive(Clone, Copy)]
struct Pose {
    position: [f32; 3],
    target: [f32; 3],
    fovy: f32,
    perspective: bool,
    bank: f32,
}

pub(super) struct CameraRig {
    settings: camera::CameraSettings,
    current: Option<Pose>,
    position_velocity: [f32; 3],
    target_velocity: [f32; 3],
    fovy_velocity: f32,
    bank_velocity: f32,
    impact: Option<(u64, u64)>,
}

impl CameraRig {
    pub(super) fn new() -> Self {
        Self {
            settings: camera::CameraSettings::default(),
            current: None,
            position_velocity: [0.0; 3],
            target_velocity: [0.0; 3],
            fovy_velocity: 0.0,
            bank_velocity: 0.0,
            impact: None,
        }
    }

    pub(super) fn toggle(&mut self) {
        self.settings.toggle_mode();
    }

    pub(super) fn toggle_reduced_motion(&mut self) {
        self.settings.toggle_reduced_motion();
    }

    fn impact_state(&mut self, snapshot: &GameSnapshot) -> (Option<u8>, u64) {
        if snapshot.events.iter().any(|event| {
            matches!(
                event,
                crate::gameplay::GameEvent::MeteorHit | crate::gameplay::GameEvent::ShipLoss
            )
        }) {
            self.impact = Some((snapshot.tick, snapshot.tick));
        }
        let impact_age = self
            .impact
            .map(|(tick, _)| (snapshot.tick.saturating_sub(tick).min(u64::from(u8::MAX))) as u8);
        if impact_age.is_some_and(|age| age >= camera::CAMERA_TUNING.impact_shake_ticks) {
            self.impact = None;
        }
        let impact_seed = self.impact.map_or(snapshot.tick, |(_, seed)| seed);
        (impact_age, impact_seed)
    }

    fn camera(
        &mut self,
        snapshot: &GameSnapshot,
        tier: Tier,
        core_mode: Option<ferripak::CameraMode>,
    ) -> Camera3D {
        let tuning = camera::CAMERA_TUNING;
        let (impact_age, impact_seed) = self.impact_state(snapshot);
        let mode = camera::effective_mode(self.settings.selected_mode(), core_mode);
        let reduced_motion = self.settings.reduced_motion();
        let plan = camera::plan(mode, snapshot, reduced_motion, impact_age, impact_seed);
        let target_x =
            world(plan.target.0) * tuning.chase_target_follow_gain + world(plan.look_ahead.0);
        let target_z =
            world(plan.target.1) * tuning.chase_target_follow_gain + world(plan.look_ahead.1);
        let target = [target_x + plan.stage_sweep, 0.0, target_z];
        let shake = [plan.shake.0, 0.0, plan.shake.1];
        let desired = if plan.perspective {
            Pose {
                position: [
                    target[0] + shake[0],
                    tuning.chase_height_units,
                    target[2] + tuning.chase_trailing_distance_units + shake[2],
                ],
                target: [target[0] + shake[0], target[1], target[2] + shake[2]],
                fovy: tuning.chase_fov_degrees,
                perspective: true,
                bank: plan.bank,
            }
        } else {
            Pose {
                position: [
                    target[0] + shake[0],
                    tuning.overhead_height_units,
                    target[2] + shake[2],
                ],
                target: [target[0] + shake[0], target[1], target[2] + shake[2]],
                fovy: tuning.overhead_fov_degrees,
                perspective: false,
                bank: 0.0,
            }
        };
        let settle = !super::scene::camera_interpolation_enabled(
            tier.quality(),
            snapshot.mode,
            snapshot.wave_tick,
        ) || reduced_motion;
        let pose = if settle {
            self.position_velocity = [0.0; 3];
            self.target_velocity = [0.0; 3];
            self.fovy_velocity = 0.0;
            self.bank_velocity = 0.0;
            desired
        } else if let Some(current) = self.current {
            spring(
                current,
                desired,
                &mut self.position_velocity,
                &mut self.target_velocity,
                &mut self.fovy_velocity,
                &mut self.bank_velocity,
                if tier == Tier::Ultra {
                    tuning.ultra_spring_stiffness
                } else {
                    tuning.standard_spring_stiffness
                },
                tuning.spring_damping,
            )
        } else {
            desired
        };
        self.current = Some(pose);
        Camera3D {
            position: vec3(pose.position[0], pose.position[1], pose.position[2]),
            target: vec3(pose.target[0], pose.target[1], pose.target[2]),
            up: if pose.perspective {
                vec3(pose.bank, 1.0, 0.0)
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

fn spring(
    from: Pose,
    to: Pose,
    position_velocity: &mut [f32; 3],
    target_velocity: &mut [f32; 3],
    fovy_velocity: &mut f32,
    bank_velocity: &mut f32,
    stiffness: f32,
    damping: f32,
) -> Pose {
    let advance = |current: f32, velocity: &mut f32, desired: f32| {
        *velocity = (*velocity + (desired - current) * stiffness) * damping;
        current + *velocity
    };
    Pose {
        position: std::array::from_fn(|i| {
            advance(from.position[i], &mut position_velocity[i], to.position[i])
        }),
        target: std::array::from_fn(|i| {
            advance(from.target[i], &mut target_velocity[i], to.target[i])
        }),
        fovy: advance(from.fovy, fovy_velocity, to.fovy),
        perspective: to.perspective,
        bank: advance(from.bank, bank_velocity, to.bank),
    }
}

impl Renderer {
    pub(super) fn camera(&mut self, snapshot: &GameSnapshot) -> Camera3D {
        self.presentation
            .camera
            .camera(snapshot, self.presentation.tier, ferripak::camera_mode())
    }
}
