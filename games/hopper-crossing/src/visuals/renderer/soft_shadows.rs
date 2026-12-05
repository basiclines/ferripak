use std::ffi::CString;

use raylib::*;

use super::SceneFrame;
use crate::visuals::shaders;

pub(super) struct SoftShadowProgram {
    pub(super) shader: Shader,
    pub(super) valid: bool,
}

impl SoftShadowProgram {
    pub(super) fn new() -> Self {
        let fragment =
            CString::new(shaders::SOFT_SHADOW_FRAGMENT_GLES2).expect("shader source has no NUL");
        let shader = LoadShaderFromMemory(None, fragment.as_c_str());
        Self {
            shader,
            valid: GetShaderLocation(shader, c"colDiffuse") >= 0,
        }
    }
}

pub(super) fn draw(frame: &SceneFrame, shader: Shader) {
    BeginBlendMode(BLEND_ALPHA);
    BeginShaderMode(shader);
    rlDisableDepthMask();
    for object in &frame.objects {
        if !object.submerged {
            draw_shadow(
                object.x,
                object.z,
                object.width * 1.24,
                0.96,
                lane_surface_y(object.lane),
                116,
            );
        }
    }
    draw_shadow(
        frame.courier.x,
        frame.courier.z,
        1.08,
        0.88,
        lane_surface_y(frame.courier.z.round() as u8),
        if frame.courier.hopping { 78 } else { 132 },
    );
    rlEnableDepthMask();
    EndShaderMode();
    EndBlendMode();
}

fn draw_shadow(x: f32, z: f32, width: f32, depth: f32, y: f32, alpha: u8) {
    DrawCube(
        vec3(x, y, z),
        width,
        0.004,
        depth,
        Color {
            r: 5,
            g: 11,
            b: 19,
            a: alpha,
        },
    );
}

fn lane_surface_y(lane: u8) -> f32 {
    if (7..=11).contains(&lane) {
        super::water::WATER_PLANE_Y + 0.015
    } else {
        -0.054
    }
}
