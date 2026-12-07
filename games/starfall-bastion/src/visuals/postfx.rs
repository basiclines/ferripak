use raylib::*;

use super::{QualityTier, shaders};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectPass {
    #[default]
    Direct,
    Bloom,
    Reflection,
    Shadow,
}

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

struct Bloom {
    bright: RenderTexture,
    blur: RenderTexture,
}

impl Bloom {
    fn new(width: i32, height: i32) -> Self {
        Self {
            bright: target(width, height),
            blur: target(width, height),
        }
    }

    fn ready(&self) -> bool {
        self.bright.id != 0
            && self.bright.texture.id != 0
            && self.blur.id != 0
            && self.blur.texture.id != 0
    }

    fn unload(&self) {
        UnloadRenderTexture(self.bright);
        UnloadRenderTexture(self.blur);
    }
}

pub struct PostFx {
    scene: RenderTexture,
    reflection: RenderTexture,
    quarter: Bloom,
    half: Bloom,
    size: (i32, i32),
    bright_shader: Shader,
    bright_texel: i32,
    blur_shader: Shader,
    blur_direction: i32,
    grade_shader: Shader,
    shock_center: i32,
    shock_radius: i32,
    shock_strength: i32,
}

impl PostFx {
    pub fn new(width: i32, height: i32) -> Self {
        let size = (width.max(1), height.max(1));
        let bright_shader = LoadShaderFromMemory(None, shaders::BRIGHT);
        let blur_shader = LoadShaderFromMemory(None, shaders::BLUR);
        let grade_shader = LoadShaderFromMemory(None, shaders::GRADE);
        let shock_center = GetShaderLocation(grade_shader, c"shockCenter");
        let shock_radius = GetShaderLocation(grade_shader, c"shockRadius");
        let shock_strength = GetShaderLocation(grade_shader, c"shockStrength");
        Self {
            scene: target(size.0, size.1),
            reflection: target(size.0, size.1),
            quarter: Bloom::new(size.0 / 4, size.1 / 4),
            half: Bloom::new(size.0 / 2, size.1 / 2),
            size,
            bright_texel: GetShaderLocation(bright_shader, c"texel"),
            blur_direction: GetShaderLocation(blur_shader, c"direction"),
            bright_shader,
            blur_shader,
            grade_shader,
            shock_center,
            shock_radius,
            shock_strength,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        let size = (width.max(1), height.max(1));
        if size == self.size {
            return;
        }
        UnloadRenderTexture(self.scene);
        UnloadRenderTexture(self.reflection);
        self.quarter.unload();
        self.half.unload();
        self.scene = target(size.0, size.1);
        self.reflection = target(size.0, size.1);
        self.quarter = Bloom::new(size.0 / 4, size.1 / 4);
        self.half = Bloom::new(size.0 / 2, size.1 / 2);
        self.size = size;
    }

    pub fn medium_ready(&self) -> bool {
        self.scene_ready()
            && self.quarter.ready()
            && self.bright_texel >= 0
            && self.blur_direction >= 0
            && GetShaderLocation(self.grade_shader, c"texture0") >= 0
    }

    pub fn high_ready(&self) -> bool {
        self.medium_ready()
            && self.half.ready()
            && self.reflection.id != 0
            && self.reflection.texture.id != 0
    }

    pub fn ultra_ready(&self) -> bool {
        self.high_ready()
            && self.shock_center >= 0
            && self.shock_radius >= 0
            && self.shock_strength >= 0
    }

    pub fn reflection(&self) -> Texture {
        self.reflection.texture
    }

    pub fn begin_scene(&self) {
        BeginTextureMode(self.scene);
    }

    pub fn end_scene(&self) {
        EndTextureMode();
    }

    pub fn begin_reflection_target(&self, sky: u32) {
        BeginTextureMode(self.reflection);
        ClearBackground(Color::hex(sky));
    }

    pub fn end_reflection(&self) {
        EndTextureMode();
    }

    pub fn finish(&self, tier: QualityTier, shockwave: Option<([f32; 2], f32, f32)>) {
        let bloom = if tier == QualityTier::Medium {
            &self.quarter
        } else {
            &self.half
        };
        self.glow(bloom);
        let (center, radius, strength) = shockwave.unwrap_or(([0.5, 0.5], 0.0, 0.0));
        if self.shock_center >= 0 {
            SetShaderValue(self.grade_shader, self.shock_center, &center);
        }
        if self.shock_radius >= 0 {
            SetShaderValue(self.grade_shader, self.shock_radius, &radius);
        }
        if self.shock_strength >= 0 {
            SetShaderValue(self.grade_shader, self.shock_strength, &strength);
        }
        BeginShaderMode(self.grade_shader);
        blit(
            self.scene.texture,
            screen_width(),
            screen_height(),
            Color::WHITE,
        );
        EndShaderMode();
        BeginBlendMode(BLEND_ADDITIVE);
        let alpha = if tier == QualityTier::Ultra { 84 } else { 142 };
        blit(
            bloom.bright.texture,
            screen_width(),
            screen_height(),
            Color {
                a: alpha,
                ..Color::WHITE
            },
        );
        EndBlendMode();
    }

    fn scene_ready(&self) -> bool {
        self.scene.id != 0 && self.scene.texture.id != 0
    }

    fn glow(&self, bloom: &Bloom) {
        let width = bloom.bright.texture.width.max(1);
        let height = bloom.bright.texture.height.max(1);
        SetShaderValue(
            self.bright_shader,
            self.bright_texel,
            &[1.0 / self.size.0 as f32, 1.0 / self.size.1 as f32],
        );
        pass(bloom.bright, self.bright_shader, self.scene.texture);
        SetShaderValue(
            self.blur_shader,
            self.blur_direction,
            &[1.0 / width as f32, 0.0],
        );
        pass(bloom.blur, self.blur_shader, bloom.bright.texture);
        SetShaderValue(
            self.blur_shader,
            self.blur_direction,
            &[0.0, 1.0 / height as f32],
        );
        pass(bloom.bright, self.blur_shader, bloom.blur.texture);
    }
}

impl Drop for PostFx {
    fn drop(&mut self) {
        UnloadRenderTexture(self.scene);
        UnloadRenderTexture(self.reflection);
        self.quarter.unload();
        self.half.unload();
        unsafe {
            unload_shader(self.bright_shader);
            unload_shader(self.blur_shader);
            unload_shader(self.grade_shader);
        }
    }
}

fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width.max(1), height.max(1));
    if target.texture.id != 0 {
        SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    }
    target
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
