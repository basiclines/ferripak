use super::{FxQuality, effects::VisualEffects};
#[cfg(not(target_arch = "wasm32"))]
use crate::fx_audio::camera::{CameraMode, CameraPose};
#[cfg(not(target_arch = "wasm32"))]
use crate::gameplay::GameSnapshot;

#[cfg(target_arch = "wasm32")]
mod world;

#[cfg(target_arch = "wasm32")]
mod platform {
    use raylib::*;

    use crate::gameplay::GameSnapshot;

    use super::{FxQuality, VisualEffects, world::World};
    use crate::fx_audio::camera::{CameraMode, CameraPose};
    use crate::visuals::{hud, postfx::PostFx};

    pub struct Scene {
        world: World,
        postfx: PostFx,
        fallback_reported: Option<(FxQuality, FxQuality)>,
    }

    impl Scene {
        pub fn new() -> Self {
            Self {
                world: World::new(),
                postfx: PostFx::new(),
                fallback_reported: None,
            }
        }

        pub fn draw(
            &mut self,
            snapshot: &GameSnapshot,
            requested: FxQuality,
            reduced_motion: bool,
            camera_pose: CameraPose,
            camera_mode: CameraMode,
            effects: &VisualEffects,
        ) {
            self.postfx.resize();
            let active = self
                .postfx
                .active_quality(requested, self.world.shader_ready());
            self.log_fallback(requested, active);
            let camera = camera(camera_pose);

            BeginDrawing();
            if matches!(active, FxQuality::High | FxQuality::Ultra) {
                self.draw_reflection(snapshot, camera, active, reduced_motion);
            }
            if active == FxQuality::Low && !self.postfx.picture_available() {
                self.world
                    .draw(snapshot, camera, active, None, reduced_motion, effects);
            } else {
                BeginTextureMode(self.postfx.picture());
                let reflection = if matches!(active, FxQuality::High | FxQuality::Ultra) {
                    Some(self.postfx.reflection().texture)
                } else {
                    None
                };
                self.world.draw(
                    snapshot,
                    camera,
                    active,
                    reflection,
                    reduced_motion,
                    effects,
                );
                EndTextureMode();
                if active.uses_post_processing() {
                    self.postfx.finish(active);
                } else {
                    self.postfx.finish_low();
                }
            }
            hud::draw(
                snapshot,
                requested,
                active,
                reduced_motion,
                camera_mode,
                effects.flash_alpha(),
            );
            EndDrawing();
        }

        fn log_fallback(&mut self, requested: FxQuality, active: FxQuality) {
            if active == requested {
                self.fallback_reported = None;
                return;
            }
            let fallback = (requested, active);
            if self.fallback_reported != Some(fallback) {
                ferripak::trace(&format!(
                    "Tetrad Well FX fallback: requested {}, active {}",
                    requested.label(),
                    active.label()
                ));
                self.fallback_reported = Some(fallback);
            }
        }

        fn draw_reflection(
            &self,
            snapshot: &GameSnapshot,
            camera: Camera3D,
            quality: FxQuality,
            reduced_motion: bool,
        ) {
            let target = self.postfx.reflection();
            if !self.postfx.record_reflection() {
                return;
            }
            BeginTextureMode(target);
            ClearBackground(Color::BLACK);
            self.world
                .draw_reflection(snapshot, camera, quality, reduced_motion);
            EndTextureMode();
        }
    }

    fn camera(pose: CameraPose) -> Camera3D {
        Camera3D {
            position: vec3(pose.position[0], pose.position[1], pose.position[2]),
            target: vec3(pose.target[0], pose.target[1], pose.target[2]),
            up: vec3(pose.up[0], pose.up[1], pose.up[2]),
            fovy: pose.fovy,
            projection: CAMERA_PERSPECTIVE,
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use platform::Scene;

#[cfg(not(target_arch = "wasm32"))]
pub struct Scene;

#[cfg(not(target_arch = "wasm32"))]
impl Scene {
    pub const fn new() -> Self {
        Self
    }

    pub fn draw(
        &mut self,
        _snapshot: &GameSnapshot,
        _requested: FxQuality,
        _reduced_motion: bool,
        _camera: CameraPose,
        _camera_mode: CameraMode,
        _effects: &VisualEffects,
    ) {
    }
}
