use super::FxQuality;
#[cfg(not(target_arch = "wasm32"))]
use crate::gameplay::GameSnapshot;

#[cfg(target_arch = "wasm32")]
mod world;

#[cfg(target_arch = "wasm32")]
mod platform {
    use raylib::*;

    use crate::gameplay::GameSnapshot;

    use super::{FxQuality, showcase_orbit, world::World};
    use crate::visuals::{hud, postfx::PostFx};

    const UP: Vector3 = vec3(0.0, 1.0, 0.0);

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
        ) {
            self.postfx.resize();
            let active = self
                .postfx
                .active_quality(requested, self.world.shader_ready());
            self.log_fallback(requested, active);
            let camera = camera(snapshot.frame, active, reduced_motion);

            BeginDrawing();
            if matches!(active, FxQuality::High | FxQuality::Ultra) {
                self.draw_reflection(snapshot, camera, active, reduced_motion);
            }
            if active == FxQuality::Low {
                self.world
                    .draw(snapshot, camera, active, None, reduced_motion);
            } else {
                BeginTextureMode(self.postfx.picture());
                let reflection = if matches!(active, FxQuality::High | FxQuality::Ultra) {
                    Some(self.postfx.reflection().texture)
                } else {
                    None
                };
                self.world
                    .draw(snapshot, camera, active, reflection, reduced_motion);
                EndTextureMode();
                self.postfx.finish(active);
            }
            hud::draw(snapshot, requested, active, reduced_motion);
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

    fn camera(frame: u64, quality: FxQuality, reduced_motion: bool) -> Camera3D {
        let orbit = if quality == FxQuality::Ultra {
            showcase_orbit(frame, reduced_motion)
        } else {
            0.0
        };
        Camera3D {
            position: vec3(14.0 + orbit, 20.0, 23.0 - orbit * 0.3),
            target: vec3(0.0, 7.2, 0.0),
            up: UP,
            fovy: if quality == FxQuality::Ultra {
                39.0
            } else {
                43.0
            },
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

    pub fn draw(&mut self, _snapshot: &GameSnapshot, _requested: FxQuality, _reduced_motion: bool) {
    }
}

pub fn showcase_orbit(frame: u64, reduced_motion: bool) -> f32 {
    if reduced_motion {
        0.0
    } else {
        (frame as f32 / 60.0 * 0.12).sin() * 0.45
    }
}
