use ferripak::Quality;
use raylib::*;
use std::ffi::CStr;

use crate::gameplay::GameSnapshot;
use crate::visuals::{hud, postfx, scene, shaders};

mod entities;
mod geometry;
mod helpers;
mod world;

use helpers::{
    blit, color_linear, model, pass, set_emission, set_vec3, target, unload_shader, world,
};

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const WORLD_SCALE: f32 = 1.0 / 65_536.0;
const FLOOR_COLOR: u32 = 0x11232f;
const SKY: [u32; 3] = [0x07121d, 0x0b1621, 0x151925];
const BEACONS: [(f32, f32); 4] = [(-20.0, -16.0), (20.0, -16.0), (-20.0, 16.0), (20.0, 16.0)];
const SUN: [f32; 3] = [-0.38, 0.82, 0.42];
const NONE: [f32; 3] = [0.0, -100.0, 0.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Low,
    Medium,
    High,
    Ultra,
}

impl Tier {
    fn from_core(quality: Quality) -> Self {
        match quality {
            Quality::Low => Self::Low,
            Quality::Medium => Self::Medium,
            Quality::High => Self::High,
            Quality::Ultra => Self::Ultra,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    fn lower(self) -> Option<Self> {
        match self {
            Self::Ultra => Some(Self::High),
            Self::High => Some(Self::Medium),
            Self::Medium => Some(Self::Low),
            Self::Low => None,
        }
    }

    fn quality(self) -> postfx::QualityTier {
        match self {
            Self::Low => postfx::QualityTier::Low,
            Self::Medium => postfx::QualityTier::Medium,
            Self::High => postfx::QualityTier::High,
            Self::Ultra => postfx::QualityTier::Ultra,
        }
    }
}

struct Bloom {
    a: RenderTexture,
    b: RenderTexture,
}

struct Targets {
    size: (i32, i32),
    divisor: u8,
    picture: RenderTexture,
    bloom: Bloom,
}

impl Targets {
    fn new(size: (i32, i32), divisor: u8) -> Self {
        Self {
            size,
            divisor,
            picture: target(size.0, size.1),
            bloom: Bloom {
                a: target(size.0 / divisor as i32, size.1 / divisor as i32),
                b: target(size.0 / divisor as i32, size.1 / divisor as i32),
            },
        }
    }

    fn valid(&self) -> bool {
        self.picture.id != 0
            && self.picture.texture.id != 0
            && self.bloom.a.id != 0
            && self.bloom.a.texture.id != 0
            && self.bloom.b.id != 0
            && self.bloom.b.texture.id != 0
    }

    fn unload(self) {
        UnloadRenderTexture(self.picture);
        UnloadRenderTexture(self.bloom.a);
        UnloadRenderTexture(self.bloom.b);
    }
}

struct LitShader {
    shader: Shader,
    valid: bool,
    eye: i32,
    sun: i32,
    fog: i32,
    emission: i32,
    metallic: i32,
    fog_density: i32,
    positions: [i32; 4],
    colors: [i32; 4],
}

struct PostFx {
    bright: Shader,
    bright_texel: i32,
    blur: Shader,
    blur_direction: i32,
    grade: Shader,
    valid: bool,
    targets: Option<Targets>,
    size: (i32, i32),
}

struct MeshCache {
    cube: Model,
    cone: Model,
    sphere_low: Model,
    sphere_medium: Option<Model>,
    sphere_high: Option<Model>,
    sphere_ultra: Option<Model>,
}

struct Presentation {
    tier: Tier,
    last_core_quality: Option<Quality>,
    held_buttons: u16,
    frame: u32,
    fallback_reported: bool,
}

pub struct Renderer {
    lit: LitShader,
    postfx: PostFx,
    meshes: MeshCache,
    presentation: Presentation,
}

impl Renderer {
    pub fn new() -> Self {
        let shader = LoadShaderFromMemory(Some(shaders::LIT_VERTEX), shaders::LIT_FRAGMENT);
        let location = |name: &CStr| GetShaderLocation(shader, name);
        let lit = LitShader {
            valid: location(c"eyePosition") >= 0,
            eye: location(c"eyePosition"),
            sun: location(c"sunDirection"),
            fog: location(c"fogColor"),
            emission: location(c"emission"),
            metallic: location(c"metallic"),
            fog_density: location(c"fogDensity"),
            positions: [
                location(c"pointPosition0"),
                location(c"pointPosition1"),
                location(c"pointPosition2"),
                location(c"pointPosition3"),
            ],
            colors: [
                location(c"pointColor0"),
                location(c"pointColor1"),
                location(c"pointColor2"),
                location(c"pointColor3"),
            ],
            shader,
        };
        let lit_valid = lit.valid;
        let model = |mesh| {
            let mut model = LoadModelFromMesh(mesh);
            if lit_valid {
                model.set_shader(shader);
            }
            model
        };
        let bright = LoadShaderFromMemory(None, shaders::BRIGHT);
        let blur = LoadShaderFromMemory(None, shaders::BLUR);
        let grade = LoadShaderFromMemory(None, shaders::GRADE);
        let bright_texel = GetShaderLocation(bright, c"texel");
        let blur_direction = GetShaderLocation(blur, c"direction");
        let postfx_valid =
            bright_texel >= 0 && blur_direction >= 0 && GetShaderLocation(grade, c"texture0") >= 0;
        let size = (screen_width(), screen_height());
        let last_core_quality = ferripak::quality();
        let tier = last_core_quality.map_or(Tier::High, Tier::from_core);
        let held_buttons = ferripak::buttons(0);
        ferripak::set_button_label(0, ferripak::button::SELECT, "Cycle FX Quality");
        Self {
            lit,
            postfx: PostFx {
                bright,
                bright_texel,
                blur,
                blur_direction,
                grade,
                valid: postfx_valid,
                targets: None,
                size,
            },
            meshes: MeshCache {
                cube: model(GenMeshCube(1.0, 1.0, 1.0)),
                cone: model(GenMeshCone(0.5, 1.0, 8)),
                sphere_low: model(GenMeshSphere(0.5, 3, 5)),
                sphere_medium: None,
                sphere_high: None,
                sphere_ultra: None,
            },
            presentation: Presentation {
                tier,
                last_core_quality,
                held_buttons,
                frame: 0,
                fallback_reported: false,
            },
        }
    }

    pub fn reset(&mut self) {
        self.presentation.frame = 0;
        self.presentation.held_buttons = ferripak::buttons(0);
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        self.sync_tier();
        self.sync_resolution();
        self.prepare_tier();
        let view = scene::build(snapshot);
        self.presentation.frame = self.presentation.frame.wrapping_add(1);
        BeginDrawing();
        if self.presentation.tier == Tier::Low {
            self.draw_world(snapshot, self.presentation.tier);
        } else if let Some(targets) = &self.postfx.targets {
            BeginTextureMode(targets.picture);
            self.draw_world(snapshot, self.presentation.tier);
            EndTextureMode();
            self.post_process(targets);
        }
        hud::draw(
            snapshot,
            self.presentation.tier.quality(),
            view.arena_radius,
        );
        EndDrawing();
    }

    fn sync_tier(&mut self) {
        let core_quality = ferripak::quality();
        if core_quality != self.presentation.last_core_quality {
            self.presentation.tier = core_quality.map_or(Tier::High, Tier::from_core);
            self.presentation.last_core_quality = core_quality;
        }
        let held = ferripak::buttons(0);
        if held & !self.presentation.held_buttons & ferripak::button::SELECT != 0 {
            self.presentation.tier = self.presentation.tier.next();
        }
        self.presentation.held_buttons = held;
    }

    fn sync_resolution(&mut self) {
        let size = (screen_width(), screen_height());
        if size == self.postfx.size {
            return;
        }
        if let Some(targets) = self.postfx.targets.take() {
            targets.unload();
        }
        self.postfx.size = size;
    }

    fn prepare_tier(&mut self) {
        if self.presentation.tier != Tier::Low && !self.postfx.valid {
            self.presentation.tier = Tier::Low;
            if !self.presentation.fallback_reported {
                ferripak::trace("Meteor Drift: post-processing shaders unavailable; using FX LOW");
                self.presentation.fallback_reported = true;
            }
        }
        self.ensure_meshes();
        while let Some(divisor) = postfx::plan(self.presentation.tier.quality()).bloom_divisor {
            let matches_size = self.postfx.targets.as_ref().is_some_and(|targets| {
                targets.size == self.postfx.size && targets.divisor == divisor && targets.valid()
            });
            if matches_size {
                return;
            }
            if let Some(targets) = self.postfx.targets.take() {
                targets.unload();
            }
            let targets = Targets::new(self.postfx.size, divisor);
            if targets.valid() {
                self.postfx.targets = Some(targets);
                return;
            }
            targets.unload();
            if !self.presentation.fallback_reported {
                ferripak::trace(
                    "Meteor Drift: render targets unavailable; falling back to a lower FX tier",
                );
                self.presentation.fallback_reported = true;
            }
            self.presentation.tier = self.presentation.tier.lower().unwrap_or(Tier::Low);
        }
        if let Some(targets) = self.postfx.targets.take() {
            targets.unload();
        }
    }

    fn ensure_meshes(&mut self) {
        if self.presentation.tier == Tier::Medium && self.meshes.sphere_medium.is_none() {
            self.meshes.sphere_medium = Some(model(
                GenMeshSphere(0.5, 4, 6),
                self.lit.shader,
                self.lit.valid,
            ));
        }
        if matches!(self.presentation.tier, Tier::High | Tier::Ultra)
            && self.meshes.sphere_high.is_none()
        {
            self.meshes.sphere_high = Some(model(
                GenMeshSphere(0.5, 8, 12),
                self.lit.shader,
                self.lit.valid,
            ));
        }
        if self.presentation.tier == Tier::Ultra && self.meshes.sphere_ultra.is_none() {
            self.meshes.sphere_ultra = Some(model(
                GenMeshSphere(0.5, 32, 48),
                self.lit.shader,
                self.lit.valid,
            ));
        }
    }

    fn post_process(&self, targets: &Targets) {
        let bloom = &targets.bloom;
        let width = bloom.a.texture.width.max(1);
        let height = bloom.a.texture.height.max(1);
        SetShaderValue(
            self.postfx.bright,
            self.postfx.bright_texel,
            &[
                1.0 / self.postfx.size.0 as f32,
                1.0 / self.postfx.size.1 as f32,
            ],
        );
        pass(bloom.a, self.postfx.bright, targets.picture.texture);
        SetShaderValue(
            self.postfx.blur,
            self.postfx.blur_direction,
            &[1.0 / width as f32, 0.0],
        );
        pass(bloom.b, self.postfx.blur, bloom.a.texture);
        SetShaderValue(
            self.postfx.blur,
            self.postfx.blur_direction,
            &[0.0, 1.0 / height as f32],
        );
        pass(bloom.a, self.postfx.blur, bloom.b.texture);
        if postfx::plan(self.presentation.tier.quality()).lens_glow {
            SetShaderValue(
                self.postfx.blur,
                self.postfx.blur_direction,
                &[2.5 / width as f32, 0.0],
            );
            pass(bloom.b, self.postfx.blur, bloom.a.texture);
            SetShaderValue(
                self.postfx.blur,
                self.postfx.blur_direction,
                &[0.0, 2.5 / height as f32],
            );
            pass(bloom.a, self.postfx.blur, bloom.b.texture);
        }
        BeginShaderMode(self.postfx.grade);
        blit(targets.picture.texture, self.postfx.size, Color::WHITE);
        EndShaderMode();
        BeginBlendMode(BLEND_ADDITIVE);
        blit(
            bloom.a.texture,
            self.postfx.size,
            Color {
                a: if self.presentation.tier == Tier::Ultra {
                    95
                } else {
                    145
                },
                ..Color::WHITE
            },
        );
        EndBlendMode();
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(targets) = self.postfx.targets.take() {
            targets.unload();
        }
        UnloadModel(self.meshes.cube);
        UnloadModel(self.meshes.cone);
        UnloadModel(self.meshes.sphere_low);
        if let Some(model) = self.meshes.sphere_medium.take() {
            UnloadModel(model);
        }
        if let Some(model) = self.meshes.sphere_high.take() {
            UnloadModel(model);
        }
        if let Some(model) = self.meshes.sphere_ultra.take() {
            UnloadModel(model);
        }
        unload_shader(self.lit.shader);
        unload_shader(self.postfx.bright);
        unload_shader(self.postfx.blur);
        unload_shader(self.postfx.grade);
    }
}
