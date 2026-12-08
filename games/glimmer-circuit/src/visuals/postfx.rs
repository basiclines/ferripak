use super::QualityTier;

#[cfg(target_arch = "wasm32")]
use raylib::*;

#[cfg(target_arch = "wasm32")]
use super::shaders::{self, ShaderVariant};

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
struct BloomSettings {
    downsample: i32,
    composite_alpha: u8,
}

#[cfg(target_arch = "wasm32")]
const MEDIUM_BLOOM: BloomSettings = BloomSettings {
    downsample: 4,
    composite_alpha: 155,
};

#[cfg(target_arch = "wasm32")]
const HIGH_BLOOM: BloomSettings = BloomSettings {
    downsample: 2,
    composite_alpha: 155,
};

#[cfg(target_arch = "wasm32")]
const ULTRA_BLOOM: BloomSettings = BloomSettings {
    downsample: 2,
    composite_alpha: 90,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostFxPlan {
    pub bloom: bool,
    pub reflection: bool,
    pub soft_contact_shadows: bool,
    pub point_lights: u8,
}

pub const fn plan_for(tier: QualityTier) -> PostFxPlan {
    match tier {
        QualityTier::Low => PostFxPlan {
            bloom: false,
            reflection: false,
            soft_contact_shadows: false,
            point_lights: 0,
        },
        QualityTier::Medium => PostFxPlan {
            bloom: true,
            reflection: false,
            soft_contact_shadows: false,
            point_lights: 2,
        },
        QualityTier::High => PostFxPlan {
            bloom: true,
            reflection: true,
            soft_contact_shadows: false,
            point_lights: 4,
        },
        QualityTier::Ultra => PostFxPlan {
            bloom: true,
            reflection: true,
            soft_contact_shadows: true,
            point_lights: 4,
        },
    }
}

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

#[cfg(target_arch = "wasm32")]
struct BloomTargets {
    bright: RenderTexture,
    blur: RenderTexture,
}

#[cfg(target_arch = "wasm32")]
impl BloomTargets {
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

#[cfg(target_arch = "wasm32")]
pub struct PostFx {
    scene: RenderTexture,
    quarter: BloomTargets,
    half: BloomTargets,
    size: (i32, i32),
    bright_shader: Shader,
    blur_shader: Shader,
    grade_shader: Shader,
    shadow_shader: Shader,
    texel: i32,
    direction: i32,
    bright_ready: bool,
    blur_ready: bool,
    grade_ready: bool,
    shadow_ready: bool,
}

#[cfg(target_arch = "wasm32")]
impl PostFx {
    pub fn new(width: i32, height: i32, variant: ShaderVariant) -> Self {
        let size = (width.max(1), height.max(1));
        let (post_vertex, bright, blur, grade, shadow_vertex, shadow_fragment) = match variant {
            ShaderVariant::Gles2 => (
                shaders::POST_VERTEX_GLES2,
                shaders::POST_FRAGMENT_GLES2,
                shaders::BLUR_FRAGMENT_GLES2,
                shaders::GRADE_FRAGMENT_GLES2,
                shaders::SHADOW_VERTEX_GLES2,
                shaders::SHADOW_FRAGMENT_GLES2,
            ),
            ShaderVariant::Gl33 => (
                shaders::POST_VERTEX_GL33,
                shaders::POST_FRAGMENT_GL33,
                shaders::BLUR_FRAGMENT_GL33,
                shaders::GRADE_FRAGMENT_GL33,
                shaders::SHADOW_VERTEX_GL33,
                shaders::SHADOW_FRAGMENT_GL33,
            ),
        };
        let bright_shader = LoadShaderFromMemory(Some(post_vertex), bright);
        let blur_shader = LoadShaderFromMemory(Some(post_vertex), blur);
        let grade_shader = LoadShaderFromMemory(Some(post_vertex), grade);
        let shadow_shader = LoadShaderFromMemory(Some(shadow_vertex), shadow_fragment);
        let texel = GetShaderLocation(bright_shader, c"texel");
        let direction = GetShaderLocation(blur_shader, c"direction");
        let bright_ready = texel >= 0 && GetShaderLocation(bright_shader, c"texture0") >= 0;
        let blur_ready = direction >= 0 && GetShaderLocation(blur_shader, c"texture0") >= 0;
        let grade_ready = GetShaderLocation(grade_shader, c"texture0") >= 0;
        let shadow_ready = GetShaderLocation(shadow_shader, c"colDiffuse") >= 0;
        Self {
            scene: target(size.0, size.1),
            quarter: BloomTargets::new(
                size.0 / MEDIUM_BLOOM.downsample,
                size.1 / MEDIUM_BLOOM.downsample,
            ),
            half: BloomTargets::new(
                size.0 / HIGH_BLOOM.downsample,
                size.1 / HIGH_BLOOM.downsample,
            ),
            size,
            bright_shader,
            blur_shader,
            grade_shader,
            shadow_shader,
            texel,
            direction,
            bright_ready,
            blur_ready,
            grade_ready,
            shadow_ready,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        let size = (width.max(1), height.max(1));
        if size == self.size {
            return;
        }
        self.unload_targets();
        self.scene = target(size.0, size.1);
        self.quarter = BloomTargets::new(
            size.0 / MEDIUM_BLOOM.downsample,
            size.1 / MEDIUM_BLOOM.downsample,
        );
        self.half = BloomTargets::new(
            size.0 / HIGH_BLOOM.downsample,
            size.1 / HIGH_BLOOM.downsample,
        );
        self.size = size;
    }

    pub fn active_tier(&self, requested: QualityTier, lit_ready: bool) -> QualityTier {
        if !lit_ready {
            return QualityTier::Low;
        }
        if requested == QualityTier::Low {
            return QualityTier::Low;
        }
        if !self.medium_ready() {
            return QualityTier::Low;
        }
        if requested == QualityTier::Medium || !self.high_ready() {
            return QualityTier::Medium;
        }
        if requested == QualityTier::Ultra && !self.ultra_ready() {
            return QualityTier::High;
        }
        requested
    }

    pub fn begin_scene(&self) {
        BeginTextureMode(self.scene);
    }

    pub fn end_scene(&self) {
        EndTextureMode();
    }

    pub fn shadow_shader(&self) -> Option<Shader> {
        self.shadow_ready.then_some(self.shadow_shader)
    }

    pub fn finish(&self, tier: QualityTier) {
        let settings = bloom_settings(tier);
        let bloom = if settings.downsample == MEDIUM_BLOOM.downsample {
            &self.quarter
        } else {
            &self.half
        };
        self.glow(bloom);
        BeginShaderMode(self.grade_shader);
        blit(
            self.scene.texture,
            screen_width(),
            screen_height(),
            Color::WHITE,
        );
        EndShaderMode();
        BeginBlendMode(BLEND_ADDITIVE);
        blit(
            bloom.bright.texture,
            screen_width(),
            screen_height(),
            Color {
                a: settings.composite_alpha,
                ..Color::WHITE
            },
        );
        EndBlendMode();
    }

    fn medium_ready(&self) -> bool {
        self.scene.id != 0
            && self.scene.texture.id != 0
            && self.quarter.ready()
            && self.bright_ready
            && self.blur_ready
            && self.grade_ready
    }

    fn high_ready(&self) -> bool {
        self.medium_ready() && self.half.ready()
    }

    fn ultra_ready(&self) -> bool {
        self.high_ready() && self.shadow_ready
    }

    fn glow(&self, bloom: &BloomTargets) {
        let width = bloom.bright.texture.width.max(1);
        let height = bloom.bright.texture.height.max(1);
        SetShaderValue(
            self.bright_shader,
            self.texel,
            &[1.0 / self.size.0 as f32, 1.0 / self.size.1 as f32],
        );
        pass(bloom.bright, self.bright_shader, self.scene.texture);
        SetShaderValue(self.blur_shader, self.direction, &[1.0 / width as f32, 0.0]);
        pass(bloom.blur, self.blur_shader, bloom.bright.texture);
        SetShaderValue(
            self.blur_shader,
            self.direction,
            &[0.0, 1.0 / height as f32],
        );
        pass(bloom.bright, self.blur_shader, bloom.blur.texture);
    }

    fn unload_targets(&self) {
        UnloadRenderTexture(self.scene);
        self.quarter.unload();
        self.half.unload();
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for PostFx {
    fn drop(&mut self) {
        self.unload_targets();
        unsafe {
            unload_shader(self.bright_shader);
            unload_shader(self.blur_shader);
            unload_shader(self.grade_shader);
            unload_shader(self.shadow_shader);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn bloom_settings(tier: QualityTier) -> BloomSettings {
    match tier {
        QualityTier::Medium => MEDIUM_BLOOM,
        QualityTier::High => HIGH_BLOOM,
        QualityTier::Ultra => ULTRA_BLOOM,
        QualityTier::Low => HIGH_BLOOM,
    }
}

#[cfg(target_arch = "wasm32")]
fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width.max(1), height.max(1));
    if target.texture.id != 0 {
        SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    }
    target
}

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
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
