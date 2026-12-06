use ferripak::Quality;
use raylib::*;
use std::ffi::CStr;

use crate::gameplay::GameSnapshot;
use crate::visuals::{hud, postfx, scene, shaders};

mod entities;
mod geometry;
mod world;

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

pub struct Renderer {
    lit: LitShader,
    bright: Shader,
    bright_texel: i32,
    blur: Shader,
    blur_direction: i32,
    grade: Shader,
    postfx_valid: bool,
    cube: Model,
    cone: Model,
    sphere_low: Model,
    sphere_medium: Option<Model>,
    sphere_high: Option<Model>,
    sphere_ultra: Option<Model>,
    targets: Option<Targets>,
    size: (i32, i32),
    tier: Tier,
    last_core_quality: Option<Quality>,
    held_buttons: u16,
    frame: u32,
    fallback_reported: bool,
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
            bright_texel,
            bright,
            blur_direction,
            blur,
            grade,
            postfx_valid,
            cube: model(GenMeshCube(1.0, 1.0, 1.0)),
            cone: model(GenMeshCone(0.5, 1.0, 8)),
            sphere_low: model(GenMeshSphere(0.5, 3, 5)),
            sphere_medium: None,
            sphere_high: None,
            sphere_ultra: None,
            targets: None,
            size,
            tier,
            last_core_quality,
            held_buttons,
            frame: 0,
            fallback_reported: false,
        }
    }

    pub fn reset(&mut self) {
        self.frame = 0;
        self.held_buttons = ferripak::buttons(0);
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot) {
        self.sync_tier();
        self.sync_resolution();
        self.prepare_tier();
        let view = scene::build(snapshot);
        self.frame = self.frame.wrapping_add(1);
        BeginDrawing();
        if self.tier == Tier::Low {
            self.draw_world(snapshot, self.tier);
        } else if let Some(targets) = &self.targets {
            BeginTextureMode(targets.picture);
            self.draw_world(snapshot, self.tier);
            EndTextureMode();
            self.post_process(targets);
        }
        hud::draw(snapshot, self.tier.quality(), view.arena_radius);
        EndDrawing();
    }

    fn sync_tier(&mut self) {
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.tier = core_quality.map_or(Tier::High, Tier::from_core);
            self.last_core_quality = core_quality;
        }
        let held = ferripak::buttons(0);
        if held & !self.held_buttons & ferripak::button::SELECT != 0 {
            self.tier = self.tier.next();
        }
        self.held_buttons = held;
    }

    fn sync_resolution(&mut self) {
        let size = (screen_width(), screen_height());
        if size == self.size {
            return;
        }
        if let Some(targets) = self.targets.take() {
            targets.unload();
        }
        self.size = size;
    }

    fn prepare_tier(&mut self) {
        if self.tier != Tier::Low && !self.postfx_valid {
            self.tier = Tier::Low;
            if !self.fallback_reported {
                ferripak::trace("Meteor Drift: post-processing shaders unavailable; using FX LOW");
                self.fallback_reported = true;
            }
        }
        self.ensure_meshes();
        while let Some(divisor) = postfx::plan(self.tier.quality()).bloom_divisor {
            let matches_size = self.targets.as_ref().is_some_and(|targets| {
                targets.size == self.size && targets.divisor == divisor && targets.valid()
            });
            if matches_size {
                return;
            }
            if let Some(targets) = self.targets.take() {
                targets.unload();
            }
            let targets = Targets::new(self.size, divisor);
            if targets.valid() {
                self.targets = Some(targets);
                return;
            }
            targets.unload();
            if !self.fallback_reported {
                ferripak::trace(
                    "Meteor Drift: render targets unavailable; falling back to a lower FX tier",
                );
                self.fallback_reported = true;
            }
            self.tier = self.tier.lower().unwrap_or(Tier::Low);
        }
        if let Some(targets) = self.targets.take() {
            targets.unload();
        }
    }

    fn ensure_meshes(&mut self) {
        if self.tier == Tier::Medium && self.sphere_medium.is_none() {
            self.sphere_medium = Some(model(
                GenMeshSphere(0.5, 4, 6),
                self.lit.shader,
                self.lit.valid,
            ));
        }
        if matches!(self.tier, Tier::High | Tier::Ultra) && self.sphere_high.is_none() {
            self.sphere_high = Some(model(
                GenMeshSphere(0.5, 8, 12),
                self.lit.shader,
                self.lit.valid,
            ));
        }
        if self.tier == Tier::Ultra && self.sphere_ultra.is_none() {
            self.sphere_ultra = Some(model(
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
            self.bright,
            self.bright_texel,
            &[1.0 / self.size.0 as f32, 1.0 / self.size.1 as f32],
        );
        pass(bloom.a, self.bright, targets.picture.texture);
        SetShaderValue(self.blur, self.blur_direction, &[1.0 / width as f32, 0.0]);
        pass(bloom.b, self.blur, bloom.a.texture);
        SetShaderValue(self.blur, self.blur_direction, &[0.0, 1.0 / height as f32]);
        pass(bloom.a, self.blur, bloom.b.texture);
        if postfx::plan(self.tier.quality()).lens_glow {
            SetShaderValue(self.blur, self.blur_direction, &[2.5 / width as f32, 0.0]);
            pass(bloom.b, self.blur, bloom.a.texture);
            SetShaderValue(self.blur, self.blur_direction, &[0.0, 2.5 / height as f32]);
            pass(bloom.a, self.blur, bloom.b.texture);
        }
        BeginShaderMode(self.grade);
        blit(targets.picture.texture, self.size, Color::WHITE);
        EndShaderMode();
        BeginBlendMode(BLEND_ADDITIVE);
        blit(
            bloom.a.texture,
            self.size,
            Color {
                a: if self.tier == Tier::Ultra { 95 } else { 145 },
                ..Color::WHITE
            },
        );
        EndBlendMode();
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(targets) = self.targets.take() {
            targets.unload();
        }
        UnloadModel(self.cube);
        UnloadModel(self.cone);
        UnloadModel(self.sphere_low);
        if let Some(model) = self.sphere_medium.take() {
            UnloadModel(model);
        }
        if let Some(model) = self.sphere_high.take() {
            UnloadModel(model);
        }
        if let Some(model) = self.sphere_ultra.take() {
            UnloadModel(model);
        }
        unload_shader(self.lit.shader);
        unload_shader(self.bright);
        unload_shader(self.blur);
        unload_shader(self.grade);
    }
}

fn model(mesh: Mesh, shader: Shader, valid: bool) -> Model {
    let mut model = LoadModelFromMesh(mesh);
    if valid {
        model.set_shader(shader);
    }
    model
}

fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width.max(1), height.max(1));
    SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    target
}

fn pass(target: RenderTexture, shader: Shader, source: Texture) {
    BeginTextureMode(target);
    BeginShaderMode(shader);
    blit(
        source,
        (target.texture.width, target.texture.height),
        Color::WHITE,
    );
    EndShaderMode();
    EndTextureMode();
}

fn blit(source: Texture, size: (i32, i32), tint: Color) {
    let from = Rectangle {
        x: 0.0,
        y: 0.0,
        width: source.width as f32,
        height: -(source.height as f32),
    };
    let to = Rectangle {
        x: 0.0,
        y: 0.0,
        width: size.0 as f32,
        height: size.1 as f32,
    };
    DrawTexturePro(source, from, to, Vector2::default(), 0.0, tint);
}

fn world(value: i32) -> f32 {
    value as f32 * WORLD_SCALE
}

fn set_vec3(shader: Shader, location: i32, value: [f32; 3]) {
    if location >= 0 {
        SetShaderValue(shader, location, &value);
    }
}

fn set_emission(shader: Shader, location: i32, value: [f32; 3]) {
    set_vec3(shader, location, value);
}

fn color_linear(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((color >> shift) & 255) as f32 / 255.0).powf(2.2))
}

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn raylib_unload_shader(shader: Shader);
}

fn unload_shader(shader: Shader) {
    unsafe { raylib_unload_shader(shader) }
}
