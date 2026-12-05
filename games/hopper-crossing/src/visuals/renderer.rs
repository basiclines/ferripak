use std::ffi::CString;

use raylib::*;

use super::{
    QualityTier,
    postfx::{self, EffectCapabilities, EffectPlan},
    scene::SceneFrame,
    shaders,
};

mod render_hud;
mod render_objects;
mod render_scene;
mod render_targets;

use render_targets::{BloomTargets, PostTargets};

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

struct LightingProgram {
    shader: Shader,
    uniforms: [i32; 14],
    valid: bool,
    ultra: bool,
}

impl LightingProgram {
    fn new(fragment: &str, ultra: bool) -> Self {
        let vertex = CString::new(shaders::VERTEX_GLES2).expect("shader source has no NUL");
        let fragment = CString::new(fragment).expect("shader source has no NUL");
        let shader = LoadShaderFromMemory(Some(vertex.as_c_str()), fragment.as_c_str());
        let names = if ultra {
            [
                c"eyePosition",
                c"keyDirection",
                c"keyColor",
                c"environmentColor",
                c"metalness",
                c"roughness",
                c"emissive",
                c"",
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
                .take(if ultra { 7 } else { uniforms.len() })
                .all(|location| *location >= 0),
            uniforms,
            ultra,
        }
    }

    fn set_frame(&self, frame: &SceneFrame, camera: Camera3D, tier: QualityTier) {
        if !self.valid {
            return;
        }
        if self.ultra {
            set(
                self.shader,
                self.uniforms[0],
                &[camera.position.x, camera.position.y, camera.position.z],
            );
            set(self.shader, self.uniforms[1], &frame.lighting.directional);
            set(
                self.shader,
                self.uniforms[2],
                &rgb(frame.lighting.key_color),
            );
            set(self.shader, self.uniforms[3], &rgb(frame.palette.horizon));
            set(self.shader, self.uniforms[4], &0.78_f32);
            set(self.shader, self.uniforms[5], &0.28_f32);
            set(self.shader, self.uniforms[6], &rgb(frame.palette.beacon));
            return;
        }
        set(self.shader, self.uniforms[0], &frame.lighting.directional);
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
                [object.x, 0.55, object.z, 3.2]
            });
            let color = light.map_or([0.0; 3], |_| rgb(frame.palette.beacon));
            set(self.shader, self.uniforms[6 + index], &position);
            set(self.shader, self.uniforms[10 + index], &color);
        }
    }
}

pub struct Renderer {
    lit: LightingProgram,
    ultra: LightingProgram,
    grade: Shader,
    bright: Shader,
    blur: Shader,
    grade_locations: [i32; 4],
    bright_threshold: i32,
    blur_direction: i32,
    targets: Option<PostTargets>,
    failed_size: Option<(i32, i32)>,
}

impl Renderer {
    pub fn new() -> Self {
        let lit = LightingProgram::new(shaders::FRAGMENT_GLES2, false);
        let ultra = LightingProgram::new(shaders::ULTRA_FRAGMENT_GLES2, true);
        let grade = post_shader(shaders::GRADE_FRAGMENT_GLES2);
        let bright = post_shader(shaders::BRIGHT_FRAGMENT_GLES2);
        let blur = post_shader(shaders::BLUR_FRAGMENT_GLES2);
        let grade_locations = [
            GetShaderLocation(grade, c"resolution"),
            GetShaderLocation(grade, c"tint"),
            GetShaderLocation(grade, c"contrast"),
            GetShaderLocation(grade, c"vignette"),
        ];
        let bright_threshold = GetShaderLocation(bright, c"threshold");
        let blur_direction = GetShaderLocation(blur, c"direction");
        Self {
            lit,
            ultra,
            grade,
            bright,
            blur,
            grade_locations,
            bright_threshold,
            blur_direction,
            targets: None,
            failed_size: None,
        }
    }

    pub fn draw(&mut self, frame: &SceneFrame) {
        if frame.requested_tier == QualityTier::Low || !self.lit.valid || !self.postfx_ready() {
            self.release_targets();
        } else {
            self.ensure_targets(frame.requested_tier);
        }
        let capabilities = self.capabilities();
        let effects = postfx::plan_with_capabilities(frame.requested_tier, capabilities);
        let camera = render_scene::camera(effects.active);
        BeginDrawing();
        if effects.active == QualityTier::Low {
            render_scene::draw_world(frame, effects.active, camera, &self.lit);
        } else {
            let targets = self
                .targets
                .as_ref()
                .expect("post-processing tier requires checked render targets");
            BeginTextureMode(targets.scene);
            render_scene::draw_world(frame, effects.active, camera, self.program(effects.active));
            EndTextureMode();
            let bloom = if effects.bloom_divisor == 4 {
                targets.quarter.as_ref()
            } else {
                targets.half.as_ref()
            }
            .expect("effect plan only enables allocated bloom targets");
            self.glow(targets, bloom);
            self.composite(frame, effects, targets, bloom);
        }
        render_hud::draw(frame, effects.active);
        EndDrawing();
    }

    fn program(&self, tier: QualityTier) -> &LightingProgram {
        if tier == QualityTier::Ultra && self.ultra.valid {
            &self.ultra
        } else {
            &self.lit
        }
    }

    fn postfx_ready(&self) -> bool {
        self.bright_threshold >= 0
            && self.blur_direction >= 0
            && self.grade_locations.iter().all(|location| *location >= 0)
    }

    fn capabilities(&self) -> EffectCapabilities {
        let Some(targets) = self.targets.as_ref() else {
            return EffectCapabilities {
                quarter_bloom: false,
                half_bloom: false,
                reflection: true,
                ultra_showcase: self.ultra.valid,
            };
        };
        let current_size = (screen_width(), screen_height());
        let post_ready = self.lit.valid
            && self.postfx_ready()
            && targets.scene_available()
            && targets.has_effect_targets()
            && targets.size == current_size;
        EffectCapabilities {
            quarter_bloom: post_ready
                && targets
                    .quarter
                    .as_ref()
                    .is_some_and(BloomTargets::available),
            half_bloom: post_ready && targets.half.as_ref().is_some_and(BloomTargets::available),
            reflection: true,
            ultra_showcase: self.ultra.valid,
        }
    }

    fn ensure_targets(&mut self, requested: QualityTier) {
        let size = (screen_width(), screen_height());
        if self
            .targets
            .as_ref()
            .is_some_and(|targets| targets.size == size && targets.supports(requested))
        {
            return;
        }
        if self.failed_size == Some(size) {
            return;
        }
        let replacement = PostTargets::new(size, requested);
        if !replacement.scene_available() || !replacement.has_effect_targets() {
            replacement.unload();
            self.failed_size = Some(size);
            return;
        }
        let requested_supported = replacement.supports(requested);
        if let Some(old) = self.targets.replace(replacement) {
            old.unload();
        }
        self.failed_size = (!requested_supported).then_some(size);
    }

    fn release_targets(&mut self) {
        if let Some(targets) = self.targets.take() {
            targets.unload();
        }
        self.failed_size = None;
    }

    fn glow(&self, targets: &PostTargets, bloom: &BloomTargets) {
        let (width, height) = (bloom.first.texture.width, bloom.first.texture.height);
        set(self.bright, self.bright_threshold, &0.66_f32);
        pass(bloom.first, self.bright, targets.scene.texture);
        set(self.blur, self.blur_direction, &[1.0 / width as f32, 0.0]);
        pass(bloom.second, self.blur, bloom.first.texture);
        set(self.blur, self.blur_direction, &[0.0, 1.0 / height as f32]);
        pass(bloom.first, self.blur, bloom.second.texture);
    }

    fn composite(
        &self,
        frame: &SceneFrame,
        effects: EffectPlan,
        targets: &PostTargets,
        bloom: &BloomTargets,
    ) {
        set(
            self.grade,
            self.grade_locations[0],
            &[targets.size.0 as f32, targets.size.1 as f32],
        );
        set(
            self.grade,
            self.grade_locations[1],
            &rgb(frame.palette.beacon),
        );
        set(self.grade, self.grade_locations[2], &1.14_f32);
        set(self.grade, self.grade_locations[3], &0.72_f32);
        BeginShaderMode(self.grade);
        blit(
            targets.scene.texture,
            targets.size.0,
            targets.size.1,
            Color::WHITE,
        );
        EndShaderMode();
        BeginBlendMode(BLEND_ADDITIVE);
        let alpha = if effects.active == QualityTier::Ultra {
            112
        } else {
            145
        };
        blit(
            bloom.first.texture,
            targets.size.0,
            targets.size.1,
            Color {
                a: alpha,
                ..Color::WHITE
            },
        );
        EndBlendMode();
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(targets) = self.targets.as_ref() {
            targets.unload();
        }
        unsafe {
            unload_shader(self.lit.shader);
            unload_shader(self.ultra.shader);
            unload_shader(self.grade);
            unload_shader(self.bright);
            unload_shader(self.blur);
        }
    }
}

fn post_shader(fragment: &str) -> Shader {
    let fragment = CString::new(fragment).expect("shader source has no NUL");
    LoadShaderFromMemory(None, fragment.as_c_str())
}

fn pass(target: RenderTexture, shader: Shader, source: Texture) {
    BeginTextureMode(target);
    BeginShaderMode(shader);
    blit(
        source,
        target.texture.width,
        target.texture.height,
        Color::WHITE,
    );
    EndShaderMode();
    EndTextureMode();
}

fn blit(source: Texture, width: i32, height: i32, tint: Color) {
    let from = Rectangle {
        x: 0.0,
        y: 0.0,
        width: source.width as f32,
        height: -(source.height as f32),
    };
    let to = Rectangle {
        x: 0.0,
        y: 0.0,
        width: width as f32,
        height: height as f32,
    };
    DrawTexturePro(source, from, to, Vector2::default(), 0.0, tint);
}

fn set<T: UniformValue>(shader: Shader, location: i32, value: &T) {
    if location >= 0 {
        SetShaderValue(shader, location, value);
    }
}

fn rgb(color: [u8; 3]) -> [f32; 3] {
    color.map(|channel| f32::from(channel) / 255.0)
}

pub(super) fn color(value: [u8; 3]) -> Color {
    Color {
        r: value[0],
        g: value[1],
        b: value[2],
        a: 255,
    }
}
