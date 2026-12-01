//! Slipstream 3D: Upgraded real-3D Wipeout-style anti-gravity racer sharing Bevy ECS rules
//! (`slipstream-ecs`) and Play loop (`slipstream-play`), rendered with Blender-modeled 3D ships
//! and landmarks, elevated mag-lev viaduct track, PBR-lite Fresnel/metallic lighting,
//! volumetric exhaust plumes, wingtip trails, and separable bloom FX presets (SELECT).

mod hud;
mod models;
mod qoi;
mod shaders;
mod track_mesh;

use std::f32::consts::TAU;

use models::AssetLibrary;
use raylib::*;
use ferripak::{CameraMode, Quality};
use slipstream_ecs::{
    Biome, EventKind, PAD_RADIUS, PickupNode, ProjectileNode, RaceSnapshot, SHIPS, TURBO_SPEED,
    VEHICLE_SCALE, Weapon, boost_strength,
    track::{Track, Vec2},
};
use slipstream_play::{FrameView, Play, Screen};
use track_mesh::{Circuit3D, LandmarkKind, Materials, SCALE, biome_look, to_world};

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const BLOOM_ALPHA: u8 = 165;
/// Exact shrouded stealth thruster exits `(x, y, z_spread)` in Blender model units for each of the 8 craft.
const NACELLE_POS: [[f32; 3]; 8] = [
    [-1.12, 0.084, 0.21],   // 0: Opus
    [-1.12, 0.082, 0.38],   // 1: Astra
    [-1.12, 0.088, 0.34],   // 2: Inkling
    [-1.12, 0.095, 0.40],   // 3: Qwen
    [-1.12, 0.076, 0.185],  // 4: GLM
    [-1.12, 0.080, 0.22],   // 5: Gemini
    [-1.14, 0.088, 0.24],   // 6: DeepSeek
    [-1.08, 0.080, 0.165],  // 7: Grok
];
const SHIP_UNIT: f32 = VEHICLE_SCALE * 0.20 * SCALE; // ~0.72 -> sleek 1.72 world-unit length

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fx {
    Low,
    Medium,
    High,
}

impl Fx {
    fn from_quality(q: Quality) -> Fx {
        match q {
            Quality::Low => Fx::Low,
            Quality::Medium => Fx::Medium,
            Quality::High | Quality::Ultra => Fx::High,
        }
    }

    fn next(self) -> Fx {
        match self {
            Fx::Low => Fx::Medium,
            Fx::Medium => Fx::High,
            Fx::High => Fx::Low,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Fx::Low => "FX LOW",
            Fx::Medium => "FX MEDIUM",
            Fx::High => "FX HIGH",
        }
    }
}

struct Bloom {
    a: RenderTexture,
    b: RenderTexture,
}

impl Bloom {
    fn new(w: i32, h: i32) -> Self {
        Self {
            a: target(w.max(1), h.max(1)),
            b: target(w.max(1), h.max(1)),
        }
    }

    fn unload(self) {
        UnloadRenderTexture(self.a);
        UnloadRenderTexture(self.b);
    }
}

struct ModelShader {
    shader: Shader,
    eye_pos: i32,
    sun_dir: i32,
    sky_top: i32,
    sky_bot: i32,
    rim_color: i32,
    fog_color: i32,
    fog_range: i32,
    tex_mix: i32,
    damage: i32,
    grey: i32,
}

struct WorldShader {
    shader: Shader,
    eye_pos: i32,
    sun_dir: i32,
    fog_color: i32,
    fog_range: i32,
    tex_mix: i32,
    spec_strength: i32,
    unlit: i32,
    water_anim: i32,
}

struct Particle {
    pos: Vector3,
    vel: Vector3,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

struct Slipstream3DGame {
    play: Play,
    scene: Scene,
}

struct Scene {
    fx: Fx,
    last_core_quality: Option<Quality>,
    wide_cam: bool,
    rt_size: (i32, i32),
    model_sh: ModelShader,
    world_sh: WorldShader,
    bright: Shader,
    texel: i32,
    blur: Shader,
    direction: i32,
    grade: Shader,
    speed_vig: i32,
    picture: RenderTexture,
    half: Bloom,
    quarter: Bloom,
    materials: Materials,
    assets: AssetLibrary,
    planet_sphere: Model,
    cube: Model,
    cone: Model,
    shadow_quad: Model,
    ag_glow_quad: Model,
    circuit: Option<Circuit3D>,
    particles: Vec<Particle>,
    hit_flash: f32,
    shake: f32,
    smooth_fov: f32,
    smooth_roll: f32,
    rng: u32,
}

impl ferripak::Game for Slipstream3DGame {
    const STATE_CAPACITY: usize = Play::STATE_CAPACITY;

    fn start() -> Self {
        InitWindow();
        rlSetClipPlanes(0.2, 440.0);
        Self {
            play: Play::new(),
            scene: Scene::new(),
        }
    }

    fn update(&mut self) {
        let frame = self.play.update();
        self.scene.draw(&frame);
    }

    fn reset(&mut self) -> bool {
        self.play.reset();
        self.scene.particles.clear();
        self.scene.hit_flash = 0.0;
        self.scene.shake = 0.0;
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(self.play.save_state())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        if self.play.load_state(data) {
            self.scene.particles.clear();
            self.scene.hit_flash = 0.0;
            self.scene.shake = 0.0;
            true
        } else {
            false
        }
    }
}

impl Scene {
    fn new() -> Self {
        let msh = LoadShaderFromMemory(Some(shaders::MODEL_VERTEX), shaders::MODEL_FRAGMENT);
        let model_sh = ModelShader {
            eye_pos: GetShaderLocation(msh, c"eyePos"),
            sun_dir: GetShaderLocation(msh, c"sunDir"),
            sky_top: GetShaderLocation(msh, c"skyTop"),
            sky_bot: GetShaderLocation(msh, c"skyBot"),
            rim_color: GetShaderLocation(msh, c"rimColor"),
            fog_color: GetShaderLocation(msh, c"fogColor"),
            fog_range: GetShaderLocation(msh, c"fogRange"),
            tex_mix: GetShaderLocation(msh, c"texMix"),
            damage: GetShaderLocation(msh, c"damage"),
            grey: GetShaderLocation(msh, c"grey"),
            shader: msh,
        };

        let wsh = LoadShaderFromMemory(Some(shaders::WORLD_VERTEX), shaders::WORLD_FRAGMENT);
        let world_sh = WorldShader {
            eye_pos: GetShaderLocation(wsh, c"eyePos"),
            sun_dir: GetShaderLocation(wsh, c"sunDir"),
            fog_color: GetShaderLocation(wsh, c"fogColor"),
            fog_range: GetShaderLocation(wsh, c"fogRange"),
            tex_mix: GetShaderLocation(wsh, c"texMix"),
            spec_strength: GetShaderLocation(wsh, c"specStrength"),
            unlit: GetShaderLocation(wsh, c"unlit"),
            water_anim: GetShaderLocation(wsh, c"waterAnim"),
            shader: wsh,
        };

        let bright = LoadShaderFromMemory(None, shaders::BRIGHT);
        let blur = LoadShaderFromMemory(None, shaders::BLUR);
        let grade = LoadShaderFromMemory(None, shaders::GRADE);

        let materials = Materials::load();
        let assets = AssetLibrary::load(msh, materials.titanium);

        let mut planet_sphere = LoadModelFromMesh(GenMeshSphere(1.0, 12, 16));
        planet_sphere.set_shader(wsh);
        let cube = LoadModelFromMesh(GenMeshCube(1.0, 1.0, 1.0));
        let cone = LoadModelFromMesh(GenMeshCone(0.5, 1.0, 8));
        let mut shadow_quad = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
        shadow_quad.set_texture(MATERIAL_MAP_DIFFUSE, materials.shadow_tex);
        let mut ag_glow_quad = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
        ag_glow_quad.set_texture(MATERIAL_MAP_DIFFUSE, materials.ag_glow_tex);

        let (w, h) = (screen_width(), screen_height());
        let core_q = ferripak::quality();
        Self {
            fx: core_q.map_or(Fx::Low, Fx::from_quality),
            last_core_quality: core_q,
            wide_cam: ferripak::camera_mode() == Some(CameraMode::Wide),
            rt_size: (w, h),
            model_sh,
            world_sh,
            texel: GetShaderLocation(bright, c"texel"),
            bright,
            direction: GetShaderLocation(blur, c"direction"),
            blur,
            speed_vig: GetShaderLocation(grade, c"speedVig"),
            grade,
            picture: target(w, h),
            half: Bloom::new(w / 2, h / 2),
            quarter: Bloom::new(w / 4, h / 4),
            materials,
            assets,
            planet_sphere,
            cube,
            cone,
            shadow_quad,
            ag_glow_quad,
            circuit: None,
            particles: Vec::new(),
            hit_flash: 0.0,
            shake: 0.0,
            smooth_fov: 54.0,
            smooth_roll: 0.0,
            rng: 0x9E37_79B9,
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

    fn draw(&mut self, frame: &FrameView<'_>) {
        let core_q = ferripak::quality();
        if core_q != self.last_core_quality {
            self.last_core_quality = core_q;
            self.fx = core_q.map_or(Fx::Low, Fx::from_quality);
        }
        self.wide_cam = ferripak::camera_mode() == Some(CameraMode::Wide);
        if frame.select_pressed {
            self.fx = self.fx.next();
        }
        self.hit_flash = (self.hit_flash - 0.035).max(0.0);
        self.shake *= 0.88;

        if let Some(track) = frame.race_track {
            let need = self.circuit.as_ref().is_none_or(|c| c.seed != track.seed);
            if need {
                if let Some(old) = self.circuit.take() {
                    old.unload();
                }
                self.circuit = Some(Circuit3D::build(track, self.world_sh.shader, &self.materials));
                self.particles.clear();
            }
        }

        let mut speed_vig = 0.0f32;
        if let Some(snap) = &frame.race {
            self.observe_events(snap);
            if let Some(me) = snap.racers.iter().find(|r| r.is_local) {
                let speed_r = (me.velocity.len() / snap.settings.vmax()).clamp(0.0, 1.25);
                let base_fov = if self.wide_cam { 58.0 } else { 52.0 };
                let target_fov = base_fov + speed_r * 11.0 + boost_strength(me.boost) * 7.5;
                self.smooth_fov += (target_fov - self.smooth_fov) * 0.10;
                self.smooth_roll += (me.bank_angle() * 0.24 - self.smooth_roll) * 0.14;
                speed_vig = ((speed_r - 0.45) * 0.8 + boost_strength(me.boost) * 0.6).clamp(0.0, 1.0);
            }
        }
        self.step_particles();

        BeginDrawing();
        self.sync_targets();
        let (w, h) = self.rt_size;
        if self.fx == Fx::Low {
            self.draw_scene_3d(frame);
        } else {
            BeginTextureMode(self.picture);
            self.draw_scene_3d(frame);
            EndTextureMode();

            let bloom = if self.fx == Fx::High { &self.half } else { &self.quarter };
            self.run_bloom(bloom);

            SetShaderValue(self.grade, self.speed_vig, &speed_vig);
            BeginShaderMode(self.grade);
            blit(self.picture.texture, w, h, Color::WHITE);
            EndShaderMode();

            BeginBlendMode(BLEND_ADDITIVE);
            blit(bloom.a.texture, w, h, Color { a: BLOOM_ALPHA, ..Color::WHITE });
            EndBlendMode();
        }

        // Crisp 2D HUD scaled cleanly from 640x360 virtual coordinates to any resolution.
        begin_virtual_2d();
        match frame.screen {
            Screen::Hangar => hud::draw_hangar_ui(frame, self.fx.name()),
            Screen::Race => {
                if let (Some(track), Some(snap)) = (frame.race_track, frame.race.as_ref()) {
                    hud::draw_race_hud(track, snap, frame.paused, self.hit_flash, self.fx.name(), frame.player_name);
                }
            }
            Screen::Results => {
                if let Some(res) = frame.results {
                    hud::draw_results_ui(res, frame.player_name);
                }
            }
        }
        end_virtual_2d();
        EndDrawing();
    }

    fn draw_scene_3d(&self, frame: &FrameView<'_>) {
        match frame.screen {
            Screen::Hangar => self.draw_hangar_3d(frame),
            Screen::Race => self.draw_race_3d(frame),
            Screen::Results => self.draw_results_3d(frame),
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn observe_events(&mut self, snap: &RaceSnapshot) {
        for ev in &snap.events {
            let Some(r) = snap.racers.iter().find(|r| r.id == ev.pilot) else {
                continue;
            };
            let origin = to_world(r.position, VEHICLE_SCALE * 0.14);
            match ev.kind {
                EventKind::Hit => {
                    if r.is_local {
                        self.hit_flash = 0.85;
                        self.shake = 0.7;
                    }
                    self.spawn_burst(origin, 16, Color { r: 255, g: 196, b: 92, a: 255 }, 0.16);
                }
                EventKind::Destroyed => {
                    if r.is_local {
                        self.hit_flash = 1.0;
                        self.shake = 1.0;
                    }
                    let col = Color::hex(SHIPS[r.ship].color);
                    self.spawn_burst(origin, 28, Color { r: 255, g: 132, b: 48, a: 255 }, 0.24);
                    self.spawn_burst(origin, 14, col, 0.20);
                }
                EventKind::Boost => {
                    self.spawn_burst(origin, 12, Color { r: 100, g: 245, b: 255, a: 255 }, 0.14);
                }
                _ => {}
            }
        }
        // Wingtip plasma trails during boost/hard drifting + smoke for damaged hulls.
        let trail_stride = if self.fx == Fx::High { 1 } else { 2 };
        if snap.tick.is_multiple_of(trail_stride) {
            for r in &snap.racers {
                if r.respawn > 0.0 || r.dnf {
                    continue;
                }
                let fwd = Vec2::from_angle(r.angle);
                let right = Vec2::new(-fwd.y, fwd.x);
                if r.boost > 0.0 || r.bank_angle().abs() > 0.18 {
                    let is_boost = r.boost > 0.0;
                    let col = if is_boost {
                        Color { r: 88, g: 244, b: 255, a: 205 }
                    } else {
                        Color { r: 255, g: 196, b: 104, a: 145 }
                    };
                    for side in [-1.0f32, 1.0] {
                        let tip = r.position - fwd * (VEHICLE_SCALE * 0.15)
                            + right * (side * VEHICLE_SCALE * 0.11);
                        let p = to_world(tip, VEHICLE_SCALE * 0.11);
                        self.particles.push(Particle {
                            pos: p,
                            vel: vec3(0.0, 0.002, 0.0),
                            life: if is_boost { 0.26 } else { 0.18 },
                            max_life: 0.26,
                            size: if is_boost { 0.09 } else { 0.06 },
                            color: col,
                        });
                    }
                }
                if snap.tick.is_multiple_of(3) && r.hull > 0.0 && r.hull < 55.0 {
                    let rear = r.position - fwd * (VEHICLE_SCALE * 0.20);
                    let pos = to_world(rear, VEHICLE_SCALE * 0.14);
                    let vx = (self.rand() - 0.5) * 0.04;
                    let vy = 0.03 + self.rand() * 0.025;
                    let vz = (self.rand() - 0.5) * 0.04;
                    self.particles.push(Particle {
                        pos,
                        vel: vec3(vx, vy, vz),
                        life: 0.55,
                        max_life: 0.55,
                        size: 0.15,
                        color: Color { r: 108, g: 114, b: 124, a: 175 },
                    });
                }
            }
        }
        let max_p = if self.fx == Fx::High { 200 } else { 130 };
        if self.particles.len() > max_p {
            let drain = self.particles.len() - max_p;
            self.particles.drain(0..drain);
        }
    }

    fn spawn_burst(&mut self, origin: Vector3, count: usize, color: Color, speed: f32) {
        for _ in 0..count {
            let a = self.rand() * TAU;
            let spd = speed * (0.35 + self.rand() * 0.85);
            let up = 0.03 + self.rand() * 0.08;
            let life = 0.28 + self.rand() * 0.25;
            let size = 0.035 + self.rand() * 0.04;
            self.particles.push(Particle {
                pos: origin,
                vel: vec3(a.cos() * spd, up, a.sin() * spd),
                life,
                max_life: 0.55,
                size,
                color,
            });
        }
    }

    fn step_particles(&mut self) {
        for p in &mut self.particles {
            p.pos.x += p.vel.x;
            p.pos.y += p.vel.y;
            p.pos.z += p.vel.z;
            if p.vel.y != 0.002 {
                p.vel.y -= 0.004;
            }
            p.life -= slipstream_ecs::STEP;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn set_model_light(
        &self,
        eye: Vector3,
        sun: [f32; 3],
        sky_top: [f32; 3],
        sky_bot: [f32; 3],
        rim: [f32; 3],
        fog_color: [f32; 3],
        fog_range: [f32; 2],
    ) {
        let m = &self.model_sh;
        SetShaderValue(m.shader, m.eye_pos, &[eye.x, eye.y, eye.z]);
        SetShaderValue(m.shader, m.sun_dir, &sun);
        SetShaderValue(m.shader, m.sky_top, &sky_top);
        SetShaderValue(m.shader, m.sky_bot, &sky_bot);
        SetShaderValue(m.shader, m.rim_color, &rim);
        SetShaderValue(m.shader, m.fog_color, &fog_color);
        SetShaderValue(m.shader, m.fog_range, &fog_range);
        SetShaderValue(m.shader, m.tex_mix, &0.0f32);
        SetShaderValue(m.shader, m.damage, &0.0f32);
        SetShaderValue(m.shader, m.grey, &0.0f32);
    }

    fn draw_hangar_3d(&self, frame: &FrameView<'_>) {
        ClearBackground(Color { r: 6, g: 10, b: 17, a: 255 });
        let t = frame.frame as f32 / 60.0;
        let cam = Camera3D {
            position: vec3(-0.80, 1.08, 3.68),
            target: vec3(-0.54, 0.16, 0.0),
            up: UP,
            fovy: 36.0,
            projection: CAMERA_PERSPECTIVE,
        };
        BeginMode3D(cam);
        self.set_model_light(
            cam.position,
            [0.44, 0.78, 0.44],
            [0.82, 0.90, 1.00],
            [0.14, 0.21, 0.30],
            [0.40, 0.88, 1.00],
            [0.024, 0.040, 0.068],
            [7.0, 22.0],
        );

        // Blender architectural Hangar showroom bay + 24-sided beveled turntable
        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.22f32);
        DrawModel(self.assets.hangar_bay, Vector3::default(), 1.0, Color::WHITE);

        let bob = (t * 2.0).sin() * 0.022;
        let yaw = -0.68 + t * 0.44;
        let bank = (t * 1.1).sin() * 0.05;
        let ship_pos = vec3(0.0, 0.15 + bob, 0.0);

        // Grounded soft contact shadow right on the turntable surface
        rlDisableDepthMask();
        DrawModelEx(
            self.shadow_quad,
            vec3(0.0, 0.022, 0.0),
            UP,
            -yaw.to_degrees(),
            vec3(2.35, 1.0, 1.38),
            Color { r: 255, g: 255, b: 255, a: 220 },
        );
        rlEnableDepthMask();

        self.draw_3d_ship_hull(ship_pos, yaw, bank, frame.pick, 0.96, 100.0, false, 255);

        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        DrawModelEx(
            self.ag_glow_quad,
            vec3(0.0, 0.025, 0.0),
            UP,
            -yaw.to_degrees(),
            vec3(1.85, 1.0, 1.05),
            Color { r: 255, g: 255, b: 255, a: 175 },
        );
        self.draw_3d_ship_exhaust(ship_pos, yaw, bank, frame.pick, 0.96, 0.48, 0.0, t * 8.0);
        rlEnableDepthMask();
        EndBlendMode();
        EndMode3D();
    }

    fn draw_results_3d(&self, frame: &FrameView<'_>) {
        ClearBackground(Color { r: 7, g: 11, b: 20, a: 255 });
        let Some(res) = frame.results else { return };
        let t = res.celebration_secs;
        let cam = Camera3D {
            position: vec3(-0.55, 1.18, 3.35),
            target: vec3(0.50, 0.24, 0.0),
            up: UP,
            fovy: 37.0,
            projection: CAMERA_PERSPECTIVE,
        };
        BeginMode3D(cam);
        let rim = if res.local_won { [1.0, 0.85, 0.42] } else { [0.45, 0.90, 1.0] };
        self.set_model_light(
            cam.position,
            [0.40, 0.82, 0.40],
            [0.86, 0.92, 1.0],
            [0.12, 0.16, 0.26],
            rim,
            [0.028, 0.044, 0.078],
            [7.0, 22.0],
        );
        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.22f32);
        DrawModel(self.assets.hangar_bay, vec3(-0.22, 0.0, 0.0), 0.96, Color::WHITE);

        let ship_pos = vec3(-0.22, 0.16 + (t * 2.2).sin() * 0.03, 0.0);
        let yaw = -0.35 + t * 0.60;
        rlDisableDepthMask();
        DrawModelEx(
            self.shadow_quad,
            vec3(-0.22, 0.022, 0.0),
            UP,
            -yaw.to_degrees(),
            vec3(2.35, 1.0, 1.38),
            Color { r: 255, g: 255, b: 255, a: 220 },
        );
        rlEnableDepthMask();
        self.draw_3d_ship_hull(ship_pos, yaw, 0.05, res.winner_ship, 1.00, 100.0, false, 255);
        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        DrawModelEx(
            self.ag_glow_quad,
            vec3(-0.22, 0.025, 0.0),
            UP,
            -yaw.to_degrees(),
            vec3(1.90, 1.0, 1.10),
            if res.local_won {
                Color { r: 255, g: 220, b: 120, a: 195 }
            } else {
                Color { r: 255, g: 255, b: 255, a: 175 }
            },
        );
        self.draw_3d_ship_exhaust(ship_pos, yaw, 0.05, res.winner_ship, 1.00, 0.72, 0.25, t * 10.0);
        rlEnableDepthMask();
        EndBlendMode();
        EndMode3D();
    }

    fn draw_race_3d(&self, frame: &FrameView<'_>) {
        let (Some(track), Some(snap), Some(circuit)) =
            (frame.race_track, frame.race.as_ref(), self.circuit.as_ref())
        else {
            return;
        };
        let look = biome_look(circuit.biome);
        ClearBackground(look.sky_top);

        let follow = snap
            .racers
            .iter()
            .find(|r| r.is_local)
            .or_else(|| snap.racers.first());

        let (cam, cam_pos, cam_fwd) = match follow {
            Some(r) => {
                let heading = r.chase_heading();
                let fwd = Vec2::from_angle(heading);
                let right = Vec2::new(-fwd.y, fwd.x);
                let t = snap.tick as f32 / 60.0;
                let shk = self.shake * 0.16;
                let dist = VEHICLE_SCALE * if self.wide_cam { 1.14 } else { 0.90 };
                let height = VEHICLE_SCALE * if self.wide_cam { 0.58 } else { 0.44 };
                let eye = to_world(r.position - fwd * dist, height);
                let eye = vec3(
                    eye.x + shk * (t * 53.0).sin(),
                    eye.y + shk * (t * 41.0).cos(),
                    eye.z,
                );
                let target = to_world(
                    r.position + fwd * (VEHICLE_SCALE * 1.10),
                    VEHICLE_SCALE * 0.14,
                );
                let roll = self.smooth_roll;
                let up = vec3(
                    right.x * roll.sin(),
                    roll.cos(),
                    right.y * roll.sin(),
                );
                let cam = Camera3D {
                    position: eye,
                    target,
                    up,
                    fovy: self.smooth_fov,
                    projection: CAMERA_PERSPECTIVE,
                };
                (cam, eye, vec3(fwd.x, 0.0, fwd.y))
            }
            None => {
                let cam = Camera3D {
                    position: vec3(0.0, 40.0, 40.0),
                    target: vec3(0.0, 0.0, 0.0),
                    up: UP,
                    fovy: 52.0,
                    projection: CAMERA_PERSPECTIVE,
                };
                (cam, cam.position, vec3(0.0, 0.0, -1.0))
            }
        };

        BeginMode3D(cam);

        let w = &self.world_sh;
        SetShaderValue(w.shader, w.eye_pos, &[cam_pos.x, cam_pos.y, cam_pos.z]);
        SetShaderValue(w.shader, w.sun_dir, &look.sun_dir);
        SetShaderValue(w.shader, w.fog_color, &look.sky_horizon);
        SetShaderValue(w.shader, w.water_anim, &0.0f32);

        self.set_model_light(
            cam_pos,
            look.sun_dir,
            look.sky_lit_top,
            look.sky_lit_bot,
            look.rim_color,
            look.sky_horizon,
            look.fog_range,
        );

        // Front-to-back opaque draw order lets Pi 3 VC4 Early-Z skip covered water & sky pixels!
        SetShaderValue(w.shader, w.fog_range, &look.fog_range);

        // 1. Visible Blender 3D AG-Craft ship hulls (closest to camera!)
        for r in &snap.racers {
            if r.respawn > 0.0 {
                continue;
            }
            let pos = to_world(r.position, 0.0);
            if !r.is_local && !is_visible(pos, cam_pos, cam_fwd, 125.0) {
                continue;
            }
            let bob = ((snap.tick as f32 * 0.08 + r.ship as f32).sin() * 0.03) + 0.14;
            let alpha = if r.protection > 0.0 && (snap.tick / 5).is_multiple_of(2) {
                185
            } else {
                255
            };
            self.draw_3d_ship_hull(
                vec3(pos.x, pos.y + bob, pos.z),
                r.angle,
                r.bank_angle(),
                r.ship,
                SHIP_UNIT,
                r.hull,
                r.dnf,
                alpha,
            );
        }

        // 2. Elevated viaduct deck, asphalt, markings, barriers (culled by 4 spatial quadrants!).
        let chunk_vis = |c: &track_mesh::TrackChunk| {
            let dx = c.center.x - cam_pos.x;
            let dz = c.center.z - cam_pos.z;
            dx * cam_fwd.x + dz * cam_fwd.z >= -c.radius
        };
        for c in circuit.chunks.iter().filter(|c| chunk_vis(c)) {
            if let Some(m) = c.asphalt {
                SetShaderValue(w.shader, w.tex_mix, &1.0f32);
                SetShaderValue(w.shader, w.spec_strength, &0.38f32);
                SetShaderValue(w.shader, w.unlit, &0.0f32);
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
            if let Some(m) = c.viaduct {
                SetShaderValue(w.shader, w.tex_mix, &1.0f32);
                SetShaderValue(w.shader, w.spec_strength, &0.24f32);
                SetShaderValue(w.shader, w.unlit, &0.0f32);
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
            if let Some(m) = c.markings {
                SetShaderValue(w.shader, w.tex_mix, &0.0f32);
                SetShaderValue(w.shader, w.spec_strength, &0.0f32);
                SetShaderValue(w.shader, w.unlit, &0.65f32);
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
            if let Some(m) = c.barriers {
                SetShaderValue(w.shader, w.tex_mix, &1.0f32);
                SetShaderValue(w.shader, w.spec_strength, &0.40f32);
                SetShaderValue(w.shader, w.unlit, &0.0f32);
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
            if let Some(m) = c.barrier_neon {
                SetShaderValue(w.shader, w.tex_mix, &0.0f32);
                SetShaderValue(w.shader, w.spec_strength, &0.0f32);
                SetShaderValue(w.shader, w.unlit, &1.0f32);
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
        }
        if let Some(m) = circuit.boost_pads {
            SetShaderValue(w.shader, w.tex_mix, &0.0f32);
            SetShaderValue(w.shader, w.spec_strength, &0.0f32);
            SetShaderValue(w.shader, w.unlit, &0.95f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }

        // 3. Blender 3D Start/Finish Overhead Gantry Arch & Corner Warning Chevron Pylons
        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.22f32);
        let gs = circuit.gantry_scale;
        if is_visible(circuit.gantry_pos, cam_pos, cam_fwd, 135.0) {
            DrawModelEx(
                self.assets.gantry_arch,
                circuit.gantry_pos,
                UP,
                circuit.gantry_yaw,
                vec3(gs, gs * 0.92, gs),
                Color::WHITE,
            );
        }
        for sign in &circuit.chevrons {
            if is_visible(sign.pos, cam_pos, cam_fwd, 100.0) {
                DrawModelEx(
                    self.assets.chevron_pylon,
                    sign.pos,
                    UP,
                    sign.yaw_deg,
                    vec3(0.95, 0.95, 0.95),
                    Color::WHITE,
                );
            }
        }

        // 4. Blender 3D Biome Hero Landmarks + boost chevrons + pickups + solid projectiles
        self.draw_landmarks(circuit, cam_pos, cam_fwd, snap.tick);
        for &pad in frame.boost_pads {
            let p3 = to_world(pad, 2.6);
            if is_visible(p3, cam_pos, cam_fwd, 110.0) {
                self.draw_boost_pad_chevrons(track, pad, snap.tick);
            }
        }
        for pk in &snap.pickups {
            let p3 = to_world(pk.position, 0.0);
            if is_visible(p3, cam_pos, cam_fwd, 105.0) {
                self.draw_pickup(pk, snap.tick);
            }
        }
        for pr in &snap.projectiles {
            self.draw_projectile_solid(pr, snap.tick);
        }

        // 5. Background ground plane & sky LAST so hardware Early-Z skips covered water/sky pixels!
        if let Some(m) = circuit.ground {
            let water_t = if circuit.biome == Biome::Ocean {
                1.0 + snap.tick as f32 / 60.0
            } else {
                0.0
            };
            SetShaderValue(w.shader, w.water_anim, &water_t);
            SetShaderValue(w.shader, w.tex_mix, &1.0f32);
            SetShaderValue(w.shader, w.spec_strength, &if circuit.biome == Biome::Ocean { 0.65f32 } else { 0.0 });
            SetShaderValue(w.shader, w.unlit, &0.0f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            SetShaderValue(w.shader, w.water_anim, &0.0f32);
        }

        rlDisableDepthMask();
        SetShaderValue(w.shader, w.tex_mix, &0.0f32);
        SetShaderValue(w.shader, w.spec_strength, &0.0f32);
        SetShaderValue(w.shader, w.unlit, &1.0f32);
        SetShaderValue(w.shader, w.fog_range, &[500.0f32, 900.0]);
        if let Some(dome) = circuit.sky_dome {
            rlDisableBackfaceCulling();
            DrawModel(dome, vec3(cam_pos.x, 0.0, cam_pos.z), 1.0, Color::WHITE);
            rlEnableBackfaceCulling();
        }
        SetShaderValue(w.shader, w.unlit, &0.0f32);
        let planet_pos = vec3(
            cam_pos.x + look.planet_pos.x,
            cam_pos.y + look.planet_pos.y,
            cam_pos.z + look.planet_pos.z,
        );
        DrawModel(self.planet_sphere, planet_pos, look.planet_radius, look.planet_color);
        if let Some(stars) = circuit.stars_model {
            SetShaderValue(w.shader, w.unlit, &1.0f32);
            rlDisableBackfaceCulling();
            DrawModel(stars, cam_pos, 1.0, Color::WHITE);
            rlEnableBackfaceCulling();
        }
        rlEnableDepthMask();
        SetShaderValue(w.shader, w.fog_range, &look.fog_range);

        // 6. Translucent holographic track energy fences (Medium/High FX, quadrant-culled)
        if self.fx != Fx::Low {
            rlDisableDepthMask();
            SetShaderValue(w.shader, w.tex_mix, &0.0f32);
            SetShaderValue(w.shader, w.spec_strength, &0.0f32);
            SetShaderValue(w.shader, w.unlit, &1.0f32);
            for c in circuit.chunks.iter().filter(|c| chunk_vis(c)) {
                if let Some(m) = c.energy_fence {
                    DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
                }
            }
            rlEnableDepthMask();
        }

        // 6b. Smooth grounded soft contact shadows directly on the asphalt deck beneath visible ships!
        rlDisableDepthMask();
        for r in &snap.racers {
            if r.respawn > 0.0 {
                continue;
            }
            let pos = to_world(r.position, 0.0);
            if !r.is_local && !is_visible(pos, cam_pos, cam_fwd, 120.0) {
                continue;
            }
            DrawModelEx(
                self.shadow_quad,
                vec3(pos.x, pos.y + 0.025, pos.z),
                UP,
                -r.angle.to_degrees(),
                vec3(SHIP_UNIT * 2.45, 1.0, SHIP_UNIT * 1.45),
                Color { r: 255, g: 255, b: 255, a: 225 },
            );
        }
        rlEnableDepthMask();

        // 7. Single batched additive pass: AG underglow pads, dual-layer plasma plumes, pulse cones & particles!
        let vmax = snap.settings.vmax();
        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        for r in &snap.racers {
            if r.respawn > 0.0 {
                continue;
            }
            let pos = to_world(r.position, 0.0);
            if !r.is_local && !is_visible(pos, cam_pos, cam_fwd, 125.0) {
                continue;
            }
            let bob = ((snap.tick as f32 * 0.08 + r.ship as f32).sin() * 0.03) + 0.14;
            let boost = boost_strength(r.boost);
            DrawModelEx(
                self.ag_glow_quad,
                vec3(pos.x, pos.y + 0.028, pos.z),
                UP,
                -r.angle.to_degrees(),
                vec3(SHIP_UNIT * 1.85, 1.0, SHIP_UNIT * 1.10),
                if boost > 0.1 {
                    Color { r: 120, g: 245, b: 255, a: 215 }
                } else {
                    Color { r: 255, g: 255, b: 255, a: 135 }
                },
            );
            self.draw_3d_ship_exhaust(
                vec3(pos.x, pos.y + bob, pos.z),
                r.angle,
                r.bank_angle(),
                r.ship,
                SHIP_UNIT,
                r.velocity.len() / vmax,
                boost,
                snap.tick as f32 * 0.45 + r.ship as f32,
            );
        }
        for pr in &snap.projectiles {
            if pr.weapon == Weapon::Pulse {
                let pos = to_world(pr.position, VEHICLE_SCALE * 0.08);
                let yaw = -pr.angle.to_degrees();
                rlPushMatrix();
                rlTranslatef(pos.x, pos.y + 0.06, pos.z);
                rlRotatef(yaw, 0.0, 1.0, 0.0);
                rlRotatef(-90.0, 0.0, 0.0, 1.0);
                DrawModelEx(
                    self.cone,
                    Vector3::default(),
                    UP,
                    0.0,
                    vec3(4.6, 6.9, 1.2),
                    Color { r: 80, g: 235, b: 255, a: 120 },
                );
                rlPopMatrix();
            } else if pr.weapon == Weapon::Seeker {
                let tail = to_world(pr.position - Vec2::from_angle(pr.angle) * (VEHICLE_SCALE * 0.14), VEHICLE_SCALE * 0.08);
                let yaw = -pr.angle.to_degrees();
                DrawModelEx(self.cube, tail, UP, yaw, vec3(0.42, 0.06, 0.06), Color { r: 255, g: 180, b: 72, a: 210 });
            }
        }
        for p in &self.particles {
            let f = (p.life / p.max_life).clamp(0.0, 1.0);
            let col = Color { a: (p.color.a as f32 * f) as u8, ..p.color };
            let s = p.size * (0.4 + f * 0.8);
            DrawModel(self.cube, p.pos, s, col);
        }
        rlEnableDepthMask();
        EndBlendMode();

        EndMode3D();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_3d_ship_hull(
        &self,
        pos: Vector3,
        angle: f32,
        bank: f32,
        ship: usize,
        scale: f32,
        hull: f32,
        grey: bool,
        alpha: u8,
    ) {
        let ship = ship % SHIPS.len();
        let dmg = ((65.0 - hull) / 65.0).clamp(0.0, 1.0);
        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &1.0f32);
        SetShaderValue(self.model_sh.shader, self.model_sh.damage, &dmg);
        SetShaderValue(self.model_sh.shader, self.model_sh.grey, &if grey { 1.0f32 } else { 0.0 });

        let yaw_deg = -angle.to_degrees();
        let bank_deg = bank.to_degrees();

        rlPushMatrix();
        rlTranslatef(pos.x, pos.y, pos.z);
        rlRotatef(yaw_deg, 0.0, 1.0, 0.0);
        rlRotatef(bank_deg, 1.0, 0.0, 0.0);
        rlScalef(scale, scale, scale);
        DrawModel(
            self.assets.ships[ship],
            Vector3::default(),
            1.0,
            Color { r: 255, g: 255, b: 255, a: alpha },
        );
        rlPopMatrix();

        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.0f32);
        SetShaderValue(self.model_sh.shader, self.model_sh.damage, &0.0f32);
        SetShaderValue(self.model_sh.shader, self.model_sh.grey, &0.0f32);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_3d_ship_exhaust(
        &self,
        pos: Vector3,
        angle: f32,
        bank: f32,
        ship: usize,
        scale: f32,
        speed_ratio: f32,
        turbo: f32,
        phase: f32,
    ) {
        let ship = ship % SHIPS.len();
        let pulse = phase.sin() * 0.5 + 0.5;
        let heat = exhaust_color(speed_ratio);
        let thrust = speed_ratio.min(TURBO_SPEED) + turbo * 0.54;
        // Dual-layer plasma jet: tight white-hot core nested inside a sleek outer plasma sheath.
        let flame_len = 0.14 + thrust * (0.36 + pulse * 0.05);
        let [nx, ny, spread] = NACELLE_POS[ship];

        rlPushMatrix();
        rlTranslatef(pos.x, pos.y, pos.z);
        rlRotatef(-angle.to_degrees(), 0.0, 1.0, 0.0);
        rlRotatef(bank.to_degrees(), 1.0, 0.0, 0.0);
        rlScalef(scale, scale, scale);
        for side in [-1.0f32, 1.0] {
            let z = spread * side;
            rlPushMatrix();
            rlTranslatef(nx, ny, z);
            rlRotatef(90.0, 0.0, 0.0, 1.0);
            // Outer plasma sheath
            DrawModelEx(self.cone, Vector3::default(), UP, 0.0, vec3(0.088, flame_len, 0.068), Color { a: 185, ..heat });
            // Blinding white-hot inner plasma core
            DrawModelEx(
                self.cone,
                Vector3::default(),
                UP,
                0.0,
                vec3(0.044, flame_len * 0.62, 0.036),
                Color { r: 235, g: 248, b: 255, a: 235 },
            );
            if turbo > 0.05 {
                let fa = (turbo * 165.0) as u8;
                DrawModelEx(
                    self.cone,
                    vec3(0.0, 0.0, 0.018 * side),
                    UP,
                    0.0,
                    vec3(0.115, flame_len * 1.38, 0.09),
                    if side < 0.0 {
                        Color { r: 245, g: 56, b: 168, a: fa }
                    } else {
                        Color { r: 46, g: 232, b: 255, a: fa }
                    },
                );
            }
            rlPopMatrix();
        }
        rlPopMatrix();
    }

    fn draw_landmarks(&self, circuit: &Circuit3D, cam_pos: Vector3, cam_fwd: Vector3, tick: u64) {
        let t = tick as f32 / 60.0;
        for lm in &circuit.landmarks {
            if !is_visible(lm.pos, cam_pos, cam_fwd, 125.0) {
                continue;
            }
            let metal_mix = match lm.kind {
                LandmarkKind::Turbine
                | LandmarkKind::SeaRelay
                | LandmarkKind::SolarArray
                | LandmarkKind::Habitat => 0.22f32,
                _ => 0.0f32,
            };
            SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &metal_mix);
            match lm.kind {
                LandmarkKind::Turbine => {
                    DrawModelEx(self.assets.turbine_tower, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                    // Attach spinning 3-blade airfoil rotor directly to the turbine nacelle nose!
                    let spin = t * 145.0 + lm.phase.to_degrees();
                    rlPushMatrix();
                    rlTranslatef(lm.pos.x, lm.pos.y + lm.scale.y * 0.88, lm.pos.z);
                    rlRotatef(lm.yaw_deg, 0.0, 1.0, 0.0);
                    rlTranslatef(lm.scale.x * 0.19, 0.0, 0.0);
                    rlRotatef(spin, 1.0, 0.0, 0.0);
                    let rs = lm.scale.y * 0.54;
                    DrawModel(self.assets.turbine_rotor, Vector3::default(), rs, Color::WHITE);
                    rlPopMatrix();
                }
                LandmarkKind::SeaRelay => {
                    DrawModelEx(self.assets.sea_relay, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                }
                LandmarkKind::SeaStack => {
                    DrawModelEx(self.assets.sea_stack, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                }
                LandmarkKind::DesertMesa => {
                    DrawModelEx(self.assets.desert_mesa, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                }
                LandmarkKind::DesertSpire => {
                    DrawModelEx(self.assets.desert_spire, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                }
                LandmarkKind::SolarArray => {
                    DrawModelEx(self.assets.solar_array, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                }
                LandmarkKind::Habitat => {
                    DrawModelEx(self.assets.habitat_ring, lm.pos, UP, lm.yaw_deg, lm.scale, Color::WHITE);
                    let spin = t * 24.0 + lm.phase.to_degrees();
                    rlPushMatrix();
                    rlTranslatef(lm.pos.x, lm.pos.y, lm.pos.z);
                    rlRotatef(lm.yaw_deg, 0.0, 1.0, 0.0);
                    rlRotatef(spin, 1.0, 0.0, 0.0);
                    DrawModelEx(self.assets.habitat_core, Vector3::default(), UP, 0.0, lm.scale, Color::WHITE);
                    rlPopMatrix();
                }
                LandmarkKind::Asteroid => {
                    let spin = lm.yaw_deg + t * 8.0;
                    DrawModelEx(self.assets.asteroid, lm.pos, vec3(0.4, 1.0, 0.3), spin, lm.scale, Color::WHITE);
                }
            }
        }
    }

    fn draw_boost_pad_chevrons(&self, track: &Track, center: Vec2, tick: u64) {
        let dir = track.tangent(center);
        let pos = to_world(center, 2.8);
        let rad = PAD_RADIUS * SCALE;
        let yaw = -dir.y.atan2(dir.x).to_degrees();
        let active = (tick / 6) % 3;
        rlPushMatrix();
        rlTranslatef(pos.x, pos.y, pos.z);
        rlRotatef(yaw, 0.0, 1.0, 0.0);
        for k in 0..3 {
            let x = (k as f32 - 1.0) * rad * 0.48;
            let col = if active == k {
                Color { r: 235, g: 255, b: 255, a: 255 }
            } else {
                Color { r: 48, g: 196, b: 238, a: 235 }
            };
            DrawModelEx(self.cube, vec3(x, 0.0, 0.0), UP, 0.0, vec3(rad * 0.22, 0.02, rad * 0.72), col);
        }
        rlPopMatrix();
    }

    fn draw_pickup(&self, pk: &PickupNode, tick: u64) {
        let pos = to_world(pk.position, 0.0);
        SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.20f32);
        DrawModel(self.assets.pickup_pad, pos, 0.85, Color::WHITE);
        if pk.cooldown <= 0.0 {
            SetShaderValue(self.model_sh.shader, self.model_sh.tex_mix, &0.0f32);
            let spin = (tick as f32 * 2.8) % 360.0;
            let bob = (tick as f32 * 0.09).sin() * 0.09;
            DrawModelEx(
                self.assets.pickup_crystal,
                vec3(pos.x, pos.y + 0.56 + bob, pos.z),
                UP,
                spin,
                vec3(0.85, 0.85, 0.85),
                Color::WHITE,
            );
        }
    }

    fn draw_projectile_solid(&self, pr: &ProjectileNode, tick: u64) {
        let pos = to_world(pr.position, VEHICLE_SCALE * 0.08);
        let yaw = -pr.angle.to_degrees();
        match pr.weapon {
            Weapon::Seeker => {
                DrawModelEx(self.assets.weapon_seeker, pos, UP, yaw, vec3(0.72, 0.72, 0.72), Color::WHITE);
            }
            Weapon::Mine => {
                let spin = (tick as f32 * 2.0) % 360.0;
                DrawModelEx(self.assets.weapon_mine, vec3(pos.x, pos.y - 0.14, pos.z), UP, spin, vec3(0.75, 0.75, 0.75), Color::WHITE);
            }
            Weapon::Pulse => {}
        }
    }

    fn run_bloom(&self, bloom: &Bloom) {
        let (w, h) = (bloom.a.texture.width, bloom.a.texture.height);
        SetShaderValue(self.bright, self.texel, &[1.0 / self.rt_size.0 as f32, 1.0 / self.rt_size.1 as f32]);
        pass(bloom.a, self.bright, self.picture.texture);
        SetShaderValue(self.blur, self.direction, &[1.0 / w as f32, 0.0]);
        pass(bloom.b, self.blur, bloom.a.texture);
        SetShaderValue(self.blur, self.direction, &[0.0, 1.0 / h as f32]);
        pass(bloom.a, self.blur, bloom.b.texture);
    }
}

/// Fast distance + FOV cone culling so Pi 3 VC4 skips props behind or far outside the camera.
fn is_visible(pos: Vector3, eye: Vector3, fwd: Vector3, max_dist: f32) -> bool {
    let dx = pos.x - eye.x;
    let dz = pos.z - eye.z;
    let d2 = dx * dx + dz * dz;
    if d2 > max_dist * max_dist {
        return false;
    }
    let dot = dx * fwd.x + dz * fwd.z;
    if d2 < 20.0 * 20.0 {
        return dot > -10.0;
    }
    dot > 0.0 && dot * dot > 0.20 * d2
}

fn target(width: i32, height: i32) -> RenderTexture {
    let rt = LoadRenderTexture(width, height);
    SetTextureFilter(rt.texture, TEXTURE_FILTER_BILINEAR);
    rt
}

fn pass(dst: RenderTexture, shader: Shader, src: Texture) {
    BeginTextureMode(dst);
    BeginShaderMode(shader);
    blit(src, dst.texture.width, dst.texture.height, Color::WHITE);
    EndShaderMode();
    EndTextureMode();
}

fn blit(src: Texture, width: i32, height: i32, tint: Color) {
    let from = Rectangle { x: 0.0, y: 0.0, width: src.width as f32, height: -(src.height as f32) };
    let to = Rectangle { x: 0.0, y: 0.0, width: width as f32, height: height as f32 };
    DrawTexturePro(src, from, to, Vector2::default(), 0.0, tint);
}

fn exhaust_color(speed: f32) -> Color {
    let stops: [(f32, [u8; 3]); 5] = [
        (0.0, [32, 168, 255]),
        (0.6, [68, 218, 255]),
        (0.8, [255, 178, 44]),
        (1.0, [255, 58, 32]),
        (TURBO_SPEED, [252, 252, 255]),
    ];
    let s = speed.clamp(0.0, TURBO_SPEED);
    let pair = stops.windows(2).find(|p| s <= p[1].0).unwrap_or(&stops[3..5]);
    let t = (s - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-4);
    let lerp = |a: u8, b: u8| (a as f32 * (1.0 - t) + b as f32 * t) as u8;
    Color {
        r: lerp(pair[0].1[0], pair[1].1[0]),
        g: lerp(pair[0].1[1], pair[1].1[1]),
        b: lerp(pair[0].1[2], pair[1].1[2]),
        a: 255,
    }
}

ferripak::game!(Slipstream3DGame);
