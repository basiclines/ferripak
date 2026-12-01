//! Snake 3D FX: shared Snake rules, Pi-tuned effects and an explicit desktop Ultra showcase.

mod shaders;
mod ultra;
mod ultra_shaders;

use std::f32::consts::TAU;
use std::ffi::CString;

use raylib::*;
use ferripak::Quality;
use ferripak::button::SELECT;
use snake_ecs::{GRID, PALETTES, Palette, Segment, Snake, Sound};
use snake_play::{Frame, Play};

/// Each preset keeps the effects of the one before.
#[derive(Clone, Copy, PartialEq)]
enum Fx {
    /// Per-pixel light, fog, grid lines, particles and camera motion, drawn straight to the screen.
    Low,
    /// Plus a contrast curve, a vignette and bloom at a quarter of the screen size.
    Medium,
    /// Plus floor reflections, and bloom at half the screen size.
    High,
    /// Desktop models, metallic lighting, soft contact shadows, blurred reflections and edge AA.
    Ultra,
}

impl Fx {
    fn from_quality(q: Quality) -> Fx {
        match q {
            Quality::Low => Fx::Low,
            Quality::Medium => Fx::Medium,
            Quality::High => Fx::High,
            Quality::Ultra => Fx::Ultra,
        }
    }

    fn next(self) -> Fx {
        match self {
            Fx::Low => Fx::Medium,
            Fx::Medium => Fx::High,
            Fx::High => Fx::Ultra,
            Fx::Ultra => Fx::Low,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Fx::Low => "FX LOW",
            Fx::Medium => "FX MEDIUM",
            Fx::High => "FX HIGH",
            Fx::Ultra => "FX ULTRA",
        }
    }
}

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const PILL_SIZE: f32 = 0.6;
/// The floor lets this much of the reflections below it show through, out of 255.
const FLOOR_ALPHA: u8 = 190;
/// How strongly the blurred highlights add back onto the scene, out of 255.
const BLOOM: u8 = 180;
const PARTICLES: usize = 36;
/// Particles fade over this many frames.
const PARTICLE_FRAMES: f32 = 40.0;
const INK: Color = Color::hex(0xf4f7fb);
const MARGIN: i32 = 20;

struct Game {
    play: Play,
    scene: Scene,
}

impl ferripak::Game for Game {
    const STATE_CAPACITY: usize = Play::STATE_CAPACITY;

    fn start() -> Game {
        InitWindow();
        let play = Play::new();
        ferripak::set_button_label(0, SELECT, "Cycle FX Quality");
        Game { play, scene: Scene::new() }
    }

    fn update(&mut self) {
        let frame = self.play.update();
        self.scene.draw(&frame);
    }

    fn reset(&mut self) -> bool {
        self.play.reset();
        self.scene.particles.clear();
        self.scene.shake = 0.0;
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(self.play.save_state())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        if self.play.load_state(data) {
            self.scene.particles.clear();
            self.scene.shake = 0.0;
            true
        } else {
            false
        }
    }
}

/// A pair of same-size targets the blur ping-pongs between. The bloom ends in `a`.
struct Bloom {
    a: RenderTexture,
    b: RenderTexture,
}

impl Bloom {
    fn new(width: i32, height: i32) -> Bloom {
        Bloom { a: target(width.max(1), height.max(1)), b: target(width.max(1), height.max(1)) }
    }

    fn unload(self) {
        UnloadRenderTexture(self.a);
        UnloadRenderTexture(self.b);
    }
}

/// The lit shader and its uniforms.
struct Lit {
    shader: Shader,
    emissive: i32,
    eye: i32,
    mirror: i32,
    pill_position: i32,
    pill_light: i32,
    sky: i32,
    grid: i32,
}

impl Lit {
    fn set<T: UniformValue>(&self, location: i32, value: T) {
        SetShaderValue(self.shader, location, &value);
    }
}

struct Particle {
    at: [f32; 3],
    velocity: [f32; 3],
    life: f32,
    color: u32,
}

struct Scene {
    fx: Fx,
    last_core_quality: Option<Quality>,
    rt_size: (i32, i32),
    held: u16,
    frame: u32,
    lit: Lit,
    cube: Model,
    sphere: Model,
    bright: Shader,
    texel: i32,
    blur: Shader,
    direction: i32,
    grade: Shader,
    ultra: Option<ultra::Ultra>,
    /// The whole scene, before post-processing.
    picture: RenderTexture,
    half: Bloom,
    quarter: Bloom,
    particles: Vec<Particle>,
    /// The pill's color last frame, before an eaten pill changes the palette.
    pill: u32,
    /// How hard the camera shakes after a crash, from 1 down to 0.
    shake: f32,
    seed: u32,
}

impl Scene {
    fn new() -> Scene {
        let shader = LoadShaderFromMemory(Some(shaders::LIT_VERTEX), shaders::LIT_FRAGMENT);
        let at = |name| GetShaderLocation(shader, name);
        let lit = Lit {
            emissive: at(c"emissive"),
            eye: at(c"eye"),
            mirror: at(c"mirror"),
            pill_position: at(c"pillPosition"),
            pill_light: at(c"pillLight"),
            sky: at(c"sky"),
            grid: at(c"grid"),
            shader,
        };
        let model = |mesh| {
            let mut model = LoadModelFromMesh(mesh);
            model.set_shader(shader);
            model
        };
        let bright = LoadShaderFromMemory(None, shaders::BRIGHT);
        let blur = LoadShaderFromMemory(None, shaders::BLUR);
        let (w, h) = (screen_width(), screen_height());
        let core_q = ferripak::quality();
        let fx = core_q.map_or(Fx::High, Fx::from_quality);
        ferripak::trace(&format!("{} at {w}x{h}", fx.name()));
        Scene {
            fx,
            last_core_quality: core_q,
            rt_size: (w, h),
            held: 0,
            frame: 0,
            lit,
            cube: model(GenMeshCube(1.0, 1.0, 1.0)),
            sphere: model(GenMeshSphere(0.5, 12, 16)),
            texel: GetShaderLocation(bright, c"texel"),
            bright,
            direction: GetShaderLocation(blur, c"direction"),
            blur,
            grade: LoadShaderFromMemory(None, shaders::GRADE),
            ultra: None,
            picture: target(w, h),
            half: Bloom::new(w / 2, h / 2),
            quarter: Bloom::new(w / 4, h / 4),
            particles: Vec::new(),
            pill: PALETTES[0].pill,
            shake: 0.0,
            seed: 0x9e37_79b9,
        }
    }

    fn sync_targets(&mut self) {
        let size = (screen_width(), screen_height());
        if size != self.rt_size {
            UnloadRenderTexture(self.picture);
            let old_half = std::mem::replace(&mut self.half, Bloom::new(size.0 / 2, size.1 / 2));
            let old_quarter = std::mem::replace(&mut self.quarter, Bloom::new(size.0 / 4, size.1 / 4));
            old_half.unload();
            old_quarter.unload();
            self.picture = target(size.0, size.1);
            self.rt_size = size;
        }
    }

    fn draw(&mut self, frame: &Frame) {
        let core_q = ferripak::quality();
        if core_q != self.last_core_quality {
            self.last_core_quality = core_q;
            self.fx = core_q.map_or(Fx::High, Fx::from_quality);
        }
        let held = ferripak::buttons(0);
        if held & !self.held & SELECT != 0 {
            self.fx = self.fx.next();
        }
        self.held = held;
        self.frame += 1;
        let snake = frame.snake;
        let head = frame.segments.first().map_or([0.0; 3], |segment| {
            let [x, y, z, ..] = snake.pose(segment);
            [x, y, z]
        });
        match frame.sound {
            Some(Sound::Eat) => self.burst(head),
            Some(Sound::Crash) => self.shake = 1.0,
            None => {}
        }
        self.move_particles();
        self.shake *= 0.92;
        let camera = self.camera(head);

        BeginDrawing();
        self.sync_targets();
        let (w, h) = self.rt_size;
        if self.fx == Fx::Ultra {
            self.ultra.get_or_insert_with(ultra::Ultra::new).prepare(
                snake, &frame.segments, camera, self.frame, &self.half, (self.blur, self.direction),
            );
        }
        if self.fx == Fx::Low {
            self.draw_world(snake, &frame.segments, camera);
        } else {
            BeginTextureMode(self.picture);
            self.draw_world(snake, &frame.segments, camera);
            EndTextureMode();
            let bloom = if matches!(self.fx, Fx::High | Fx::Ultra) { &self.half } else { &self.quarter };
            self.glow(bloom);
            let grade = if self.fx == Fx::Ultra {
                self.ultra.as_ref().expect("Ultra resources loaded before drawing").grade
            } else {
                self.grade
            };
            BeginShaderMode(grade);
            blit(self.picture.texture, w, h, Color::WHITE);
            EndShaderMode();
            BeginBlendMode(BLEND_ADDITIVE);
            let strength = if self.fx == Fx::Ultra { 75 } else { BLOOM };
            blit(bloom.a.texture, w, h, Color { a: strength, ..Color::WHITE });
            EndBlendMode();
        }
        begin_virtual_2d();
        if self.fx == Fx::Ultra {
            ultra::hud(snake);
        } else {
            hud(snake, self.fx);
        }
        end_virtual_2d();
        EndDrawing();
        self.pill = PALETTES[snake.palette].pill;
    }

    /// Sways slowly, leans toward the head, and shakes after a crash.
    fn camera(&self, head: [f32; 3]) -> Camera3D {
        let t = self.frame as f32 / 60.0;
        let shake = self.shake * 0.3;
        if self.fx == Fx::Ultra {
            return Camera3D {
                position: vec3(2.6 + (t * 0.3).sin() * 0.25 + shake, 8.0 + shake, 18.0),
                target: vec3(head[0] * 0.06, 0.0, 3.0 + head[2] * 0.06),
                up: UP,
                fovy: 36.0,
                projection: CAMERA_PERSPECTIVE,
            };
        }
        Camera3D {
            position: vec3(1.2 * (t * 0.3).sin() + shake * (t * 61.0).sin(), 13.0 + shake * (t * 47.0).cos(), 9.0),
            target: vec3(head[0] * 0.12, 0.0, 0.8 + head[2] * 0.12),
            up: UP,
            fovy: 42.0,
            projection: CAMERA_PERSPECTIVE,
        }
    }

    fn draw_world(&self, snake: &Snake, segments: &[Segment], camera: Camera3D) {
        if self.fx == Fx::Ultra {
            self.ultra.as_ref().expect("Ultra resources loaded before drawing")
                .draw(snake, segments, camera, self.frame, &self.particles);
            return;
        }
        let colors = &PALETTES[snake.palette];
        let lit = &self.lit;
        ClearBackground(Color::hex(colors.sky));
        BeginMode3D(camera);
        let [_, _, _, _, x, y, z, ..] = snake.header(segments.len());
        let p = camera.position;
        lit.set(lit.eye, [p.x, p.y, p.z]);
        lit.set(lit.sky, linear(colors.sky));
        lit.set(lit.pill_position, [x, y, z]);
        lit.set(lit.pill_light, linear(colors.pill));
        lit.set(lit.grid, 0.0f32);
        lit.set(lit.mirror, 1.0f32);

        let reflect = self.fx == Fx::High;
        if reflect {
            // The mirror image turns triangles inside out, so both sides are drawn.
            lit.set(lit.mirror, -1.0f32);
            rlDisableBackfaceCulling();
            rlPushMatrix();
            rlScalef(1.0, -1.0, 1.0);
            self.draw_objects(snake, segments, colors);
            rlPopMatrix();
            rlEnableBackfaceCulling();
            lit.set(lit.mirror, 1.0f32);
        }
        lit.set(lit.emissive, [0.0f32; 3]);
        lit.set(lit.grid, 1.0f32);
        let floor = Color { a: if reflect { FLOOR_ALPHA } else { 255 }, ..Color::hex(colors.floor) };
        DrawModelEx(self.cube, vec3(0.0, -0.15, 0.0), UP, 0.0, vec3(GRID as f32, 0.3, GRID as f32), floor);
        lit.set(lit.grid, 0.0f32);
        self.draw_objects(snake, segments, colors);

        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        for particle in &self.particles {
            let size = 0.18 * particle.life;
            let [x, y, z] = particle.at;
            let color = Color { a: (particle.life * 255.0) as u8, ..Color::hex(particle.color) };
            DrawCube(vec3(x, y, z), size, size, size, color);
        }
        EndBlendMode();
        rlEnableDepthMask();
        EndMode3D();
    }

    /// The snake and the pill. The head and the pill glow, so the bloom picks them up.
    fn draw_objects(&self, snake: &Snake, segments: &[Segment], colors: &Palette) {
        let lit = &self.lit;
        for segment in segments {
            let [x, y, z, tilt, turn, size] = snake.pose(segment);
            let head = segment.index == 0;
            let glow = if head { scaled(colors.head, 0.05) } else { [0.0; 3] };
            lit.set(lit.emissive, glow);
            rlPushMatrix();
            rlTranslatef(x, y, z);
            rlRotatef(tilt.to_degrees(), 1.0, 0.0, 0.0);
            rlRotatef(turn.to_degrees(), 0.0, 1.0, 0.0);
            DrawModel(self.cube, Vector3::default(), size, Color::hex(if head { colors.head } else { colors.snake }));
            rlPopMatrix();
        }
        let [_, _, _, _, x, y, z, spin, _] = snake.header(segments.len());
        let pulse = (self.frame as f32 * 0.1).sin();
        lit.set(lit.emissive, scaled(colors.pill, 0.5 + 0.15 * pulse));
        let size = PILL_SIZE * (1.0 + 0.06 * pulse);
        DrawModelEx(self.sphere, vec3(x, y, z), UP, spin.to_degrees(), vec3(size, size, size), Color::hex(colors.pill));
    }

    /// Bright pass into `bloom.a`, then a blur across into `bloom.b` and down back into `bloom.a`.
    fn glow(&self, bloom: &Bloom) {
        let (width, height) = (bloom.a.texture.width, bloom.a.texture.height);
        SetShaderValue(self.bright, self.texel, &[1.0 / self.rt_size.0 as f32, 1.0 / self.rt_size.1 as f32]);
        pass(bloom.a, self.bright, self.picture.texture);
        SetShaderValue(self.blur, self.direction, &[1.0 / width as f32, 0.0]);
        pass(bloom.b, self.blur, bloom.a.texture);
        SetShaderValue(self.blur, self.direction, &[0.0, 1.0 / height as f32]);
        pass(bloom.a, self.blur, bloom.b.texture);
    }

    /// Sparks fly out of the head in the color of the pill it ate.
    fn burst(&mut self, head: [f32; 3]) {
        for _ in 0..PARTICLES {
            let angle = self.random() * TAU;
            let speed = 0.04 + self.random() * 0.06;
            let rise = 0.08 + self.random() * 0.1;
            let velocity = [angle.cos() * speed, rise, angle.sin() * speed];
            self.particles.push(Particle { at: head, velocity, life: 1.0, color: self.pill });
        }
    }

    /// Falls under gravity and bounces off the floor.
    fn move_particles(&mut self) {
        for particle in &mut self.particles {
            particle.velocity[1] -= 0.012;
            for axis in 0..3 {
                particle.at[axis] += particle.velocity[axis];
            }
            if particle.at[1] < 0.0 {
                particle.at[1] = 0.0;
                particle.velocity[1] *= -0.5;
            }
            particle.life -= 1.0 / PARTICLE_FRAMES;
        }
        self.particles.retain(|particle| particle.life > 0.0);
    }

    /// A xorshift number in [0, 1).
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
}

/// A render texture that blends between texels when drawn at another size.
fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width, height);
    SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    target
}

/// Draws `source` over the whole of `target` through `shader`.
fn pass(target: RenderTexture, shader: Shader, source: Texture) {
    BeginTextureMode(target);
    BeginShaderMode(shader);
    blit(source, target.texture.width, target.texture.height, Color::WHITE);
    EndShaderMode();
    EndTextureMode();
}

/// Stretches a render texture over a `width` x `height` target. Render textures are stored
/// upside down, so the source rectangle flips them back.
fn blit(source: Texture, width: i32, height: i32, tint: Color) {
    let from = Rectangle { x: 0.0, y: 0.0, width: source.width as f32, height: -(source.height as f32) };
    let to = Rectangle { x: 0.0, y: 0.0, width: width as f32, height: height as f32 };
    DrawTexturePro(source, from, to, Vector2::default(), 0.0, tint);
}

/// The header and footer of snake-raylib, with the preset Select changes.
fn hud(snake: &Snake, fx: Fx) {
    let status = match snake.moving {
        true => format!("SCORE {:02}  BEST {:02}", snake.score, snake.best),
        false => "PRESS D-PAD".to_string(),
    };
    text("SNAKE 3D", MARGIN, 14, 20);
    text_right(fx.name(), 19, 10);
    text("D-PAD: STEER  A: RESTART  SELECT: FX", MARGIN, 338, 10);
    text_right(&status, 338, 10);
}

fn text(line: &str, x: i32, y: i32, size: i32) {
    let line = CString::new(line).unwrap();
    DrawText(&line, x + 1, y + 1, size, Color::BLACK);
    DrawText(&line, x, y, size, INK);
}

fn text_right(line: &str, y: i32, size: i32) {
    let width = MeasureText(&CString::new(line).unwrap(), size);
    text(line, SCREEN_WIDTH - MARGIN - width, y, size);
}

/// A 0xRRGGBB color in linear light, where lighting adds up.
fn linear(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((rgb >> shift) & 255) as f32 / 255.0).powf(2.2))
}

fn scaled(rgb: u32, by: f32) -> [f32; 3] {
    linear(rgb).map(|c| c * by)
}

ferripak::game!(Game);
