use std::ffi::CString;

use raylib::*;

use super::{QualityTier, SceneFrame, water::WATER_PLANE_Y};

pub(super) struct LightingProgram {
    pub(super) shader: Shader,
    pub(super) valid: bool,
    ultra: bool,
    uniforms: [i32; 14],
}

impl LightingProgram {
    pub(super) fn new(fragment: &str, ultra: bool) -> Self {
        let vertex =
            CString::new(crate::visuals::shaders::VERTEX_GLES2).expect("shader source has no NUL");
        let fragment = CString::new(fragment).expect("shader source has no NUL");
        let shader = LoadShaderFromMemory(Some(vertex.as_c_str()), fragment.as_c_str());
        let names = if ultra {
            [
                c"eyePosition",
                c"keyDirection",
                c"keyColor",
                c"environmentColor",
                c"ambient",
                c"metalness",
                c"roughness",
                c"emissive",
                c"",
                c"",
                c"",
                c"",
                c"",
                c"",
            ]
        } else {
            [
                c"directionalLight",
                c"keyLight",
                c"ambient",
                c"emissive",
                c"fogColor",
                c"fogRange",
                c"pointLight0",
                c"pointLight1",
                c"pointLight2",
                c"pointLight3",
                c"pointColor0",
                c"pointColor1",
                c"pointColor2",
                c"pointColor3",
            ]
        };
        let uniforms = names.map(|name| {
            if name.to_bytes().is_empty() {
                -1
            } else {
                GetShaderLocation(shader, name)
            }
        });
        Self {
            shader,
            valid: uniforms
                .iter()
                .take(if ultra { 8 } else { uniforms.len() })
                .all(|location| *location >= 0),
            uniforms,
            ultra,
        }
    }

    pub(super) fn set_frame(
        &self,
        frame: &SceneFrame,
        camera: Camera3D,
        tier: QualityTier,
        reflected: bool,
    ) {
        if !self.valid {
            return;
        }
        let mut direction = frame.lighting.directional;
        if reflected {
            direction[1] = -direction[1];
        }
        if self.ultra {
            set(
                self.shader,
                self.uniforms[0],
                &[
                    camera.position.x,
                    if reflected {
                        reflected_y(camera.position.y)
                    } else {
                        camera.position.y
                    },
                    camera.position.z,
                ],
            );
            set(self.shader, self.uniforms[1], &direction);
            set(
                self.shader,
                self.uniforms[2],
                &rgb(frame.lighting.key_color),
            );
            set(self.shader, self.uniforms[3], &rgb(frame.palette.horizon));
            set(self.shader, self.uniforms[4], &frame.lighting.ambient);
            set(self.shader, self.uniforms[5], &0.48_f32);
            set(self.shader, self.uniforms[6], &0.4_f32);
            set(self.shader, self.uniforms[7], &[0.0_f32; 3]);
            return;
        }
        set(self.shader, self.uniforms[0], &direction);
        set(
            self.shader,
            self.uniforms[1],
            &rgb(frame.lighting.key_color),
        );
        set(self.shader, self.uniforms[2], &frame.lighting.ambient);
        set(self.shader, self.uniforms[3], &[0.0_f32; 3]);
        set(self.shader, self.uniforms[4], &rgb(frame.palette.sky));
        set(
            self.shader,
            self.uniforms[5],
            &[frame.lighting.fog_near, frame.lighting.fog_far],
        );
        for index in 0..4 {
            let light = (tier >= QualityTier::High && index < frame.lighting.point_lights as usize)
                .then(|| {
                    frame
                        .objects
                        .iter()
                        .filter(|object| object.emissive && !object.submerged)
                        .nth(index)
                })
                .flatten();
            let position = light.map_or([0.0, 0.0, 0.0, 0.0], |object| {
                [
                    object.x,
                    if reflected { reflected_y(0.55) } else { 0.55 },
                    object.z,
                    3.2,
                ]
            });
            let color = light.map_or([0.0; 3], |_| rgb(frame.palette.beacon));
            set(self.shader, self.uniforms[6 + index], &position);
            set(self.shader, self.uniforms[10 + index], &color);
        }
    }

    pub(super) fn set_object_emission(&self, color: [u8; 3], emissive: bool) {
        if self.ultra && self.valid {
            let emission = if emissive { rgb(color) } else { [0.0; 3] };
            set(self.shader, self.uniforms[7], &emission);
        }
    }
}

pub(super) fn set<T: UniformValue>(shader: Shader, location: i32, value: &T) {
    if location >= 0 {
        SetShaderValue(shader, location, value);
    }
}

pub(super) fn rgb(color: [u8; 3]) -> [f32; 3] {
    color.map(|channel| f32::from(channel) / 255.0)
}

fn reflected_y(y: f32) -> f32 {
    WATER_PLANE_Y * 2.0 - y
}
