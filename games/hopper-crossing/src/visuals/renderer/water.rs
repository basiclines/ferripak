use std::ffi::CString;

use raylib::*;

use super::{LightingProgram, QualityTier, SceneFrame, color, render_objects, set};
use crate::gameplay::state::TICKS_PER_SECOND;
use crate::visuals::shaders;

pub(super) const WATER_PLANE_Y: f32 = -0.045;

unsafe extern "C" {
    #[link_name = "SetShaderValueTexture"]
    fn set_shader_value_texture(shader: Shader, location: i32, texture: Texture);
}

pub(super) struct WaterProgram {
    pub(super) shader: Shader,
    pub(super) valid: bool,
    uniforms: [i32; 4],
}

#[derive(Clone, Copy)]
pub(super) struct WaterSurface<'a> {
    pub(super) program: &'a WaterProgram,
    pub(super) reflection: Texture,
    pub(super) size: (i32, i32),
}

impl WaterProgram {
    pub(super) fn new() -> Self {
        let vertex = CString::new(shaders::VERTEX_GLES2).expect("shader source has no NUL");
        let fragment =
            CString::new(shaders::WATER_FRAGMENT_GLES2).expect("shader source has no NUL");
        let shader = LoadShaderFromMemory(Some(vertex.as_c_str()), fragment.as_c_str());
        let uniforms = [
            GetShaderLocation(shader, c"reflectionTexture"),
            GetShaderLocation(shader, c"screenSize"),
            GetShaderLocation(shader, c"time"),
            GetShaderLocation(shader, c"eyePosition"),
        ];
        Self {
            shader,
            valid: uniforms.iter().all(|location| *location >= 0),
            uniforms,
        }
    }

    pub(super) fn prepare(
        &self,
        frame: &SceneFrame,
        camera: Camera3D,
        reflection: Texture,
        size: (i32, i32),
    ) {
        unsafe {
            set_shader_value_texture(self.shader, self.uniforms[0], reflection);
        }
        set(
            self.shader,
            self.uniforms[1],
            &[size.0 as f32, size.1 as f32],
        );
        set(
            self.shader,
            self.uniforms[2],
            &(frame.tick as f32 / f32::from(TICKS_PER_SECOND)),
        );
        set(
            self.shader,
            self.uniforms[3],
            &[camera.position.x, camera.position.y, camera.position.z],
        );
    }

    pub(super) fn draw_reflection(
        &self,
        target: RenderTexture,
        frame: &SceneFrame,
        tier: QualityTier,
        camera: Camera3D,
        lighting: &LightingProgram,
    ) {
        BeginTextureMode(target);
        ClearBackground(color(frame.palette.river));
        if lighting.valid {
            lighting.set_frame(frame, camera, tier, true);
            BeginShaderMode(lighting.shader);
        }
        BeginMode3D(camera);
        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlTranslatef(0.0, WATER_PLANE_Y * 2.0, 0.0);
        rlScalef(1.0, -1.0, 1.0);
        render_objects::draw_reflections(frame, tier, lighting);
        rlPopMatrix();
        rlEnableBackfaceCulling();
        EndMode3D();
        if lighting.valid {
            EndShaderMode();
        }
        EndTextureMode();
    }
}
