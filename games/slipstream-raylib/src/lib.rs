//! Slipstream (as-is migration): Playbit's Slipstream: Salt Relay brought onto Ferripak with
//! Bevy ECS (`slipstream-ecs`) + raylib GPU rendering, preserving the original 8 volumetric
//! stacked-slice ships, seamless material atlas, biomes, procedural landmarks, chase camera,
//! minimap, hangar and victory podium.

mod hud;
mod shaders;
mod world;

use std::f32::consts::TAU;

use raylib::*;
use ferripak::CameraMode;
use slipstream_ecs::{
    EventKind, PAD_RADIUS, PickupNode, ProjectileNode, RaceSnapshot, SHIPS,
    TURBO_SPEED, VEHICLE_SCALE, Weapon, boost_strength,
    track::{Track, Vec2},
};
use slipstream_play::{FrameView, Play, Screen};
use world::{DynamicPropKind, Materials, MeshBuilder, SCALE, WorldMeshes, biome_palette, to_world};

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const ENGINE_SPREAD: [f32; 8] = [0.128, 0.145, 0.145, 0.150, 0.122, 0.105, 0.123, 0.127];
const SHIP_HALF_WIDTH: f32 = 112.0 / 256.0;
const HOVER_HEIGHT: f32 = 0.16;
const SLICE_COUNT: usize = 8;

struct WorldShader {
    shader: Shader,
    eye_pos: i32,
    fog_color: i32,
    fog_range: i32,
    tex_mix: i32,
    unlit: i32,
}

struct SliceShader {
    shader: Shader,
    eye_pos: i32,
    ship_rect: i32,
    fog_color: i32,
    fog_range: i32,
    hull: i32,
    pulse: i32,
    bank: i32,
    grey: i32,
}

struct Particle {
    pos: Vector3,
    vel: Vector3,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

struct SlipstreamGame {
    play: Play,
    scene: Scene,
}

struct Scene {
    world_sh: WorldShader,
    slice_sh: SliceShader,
    materials: Materials,
    ship_stack: Model,
    ship_shadow: Model,
    planet_sphere: Model,
    cube: Model,
    cone: Model,
    disc: Model,
    sphere_sm: Model,
    world_meshes: Option<WorldMeshes>,
    particles: Vec<Particle>,
    hit_flash: f32,
    wide_cam: bool,
    last_core_cam: Option<CameraMode>,
    rng: u32,
}

impl ferripak::Game for SlipstreamGame {
    const STATE_CAPACITY: usize = Play::STATE_CAPACITY;

    fn start() -> Self {
        InitWindow();
        rlSetClipPlanes(0.2, 420.0);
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
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(self.play.save_state())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        if self.play.load_state(data) {
            self.scene.particles.clear();
            self.scene.hit_flash = 0.0;
            true
        } else {
            false
        }
    }
}

impl Scene {
    fn new() -> Self {
        let wsh = LoadShaderFromMemory(Some(shaders::WORLD_VERTEX), shaders::WORLD_FRAGMENT);
        let world_sh = WorldShader {
            eye_pos: GetShaderLocation(wsh, c"eyePos"),
            fog_color: GetShaderLocation(wsh, c"fogColor"),
            fog_range: GetShaderLocation(wsh, c"fogRange"),
            tex_mix: GetShaderLocation(wsh, c"texMix"),
            unlit: GetShaderLocation(wsh, c"unlit"),
            shader: wsh,
        };

        let ssh = LoadShaderFromMemory(Some(shaders::SLICE_VERTEX), shaders::SLICE_FRAGMENT);
        let slice_sh = SliceShader {
            eye_pos: GetShaderLocation(ssh, c"eyePos"),
            ship_rect: GetShaderLocation(ssh, c"shipRect"),
            fog_color: GetShaderLocation(ssh, c"fogColor"),
            fog_range: GetShaderLocation(ssh, c"fogRange"),
            hull: GetShaderLocation(ssh, c"hull"),
            pulse: GetShaderLocation(ssh, c"pulse"),
            bank: GetShaderLocation(ssh, c"bank"),
            grey: GetShaderLocation(ssh, c"grey"),
            shader: ssh,
        };

        let materials = Materials::load();

        // Load original Playbit 2x4 ship color + height atlases.
        const SHIPS_COLOR: &[u8] = include_bytes!("../assets/ships_color.bin");
        const SHIPS_HEIGHT: &[u8] = include_bytes!("../assets/ships_height.bin");
        let color_tex = load_texture_rgba(256, 256, SHIPS_COLOR, 1);
        SetTextureFilter(color_tex, TEXTURE_FILTER_BILINEAR);
        SetTextureWrap(color_tex, TEXTURE_WRAP_CLAMP);
        let height_tex = load_texture_rgb(256, 256, SHIPS_HEIGHT, 1);
        SetTextureFilter(height_tex, TEXTURE_FILTER_POINT);
        SetTextureWrap(height_tex, TEXTURE_WRAP_CLAMP);

        let mut ship_stack = build_slice_stack_model(ssh, color_tex, height_tex);
        ship_stack.set_shader(ssh);
        let mut ship_shadow = build_shadow_model(ssh, color_tex, height_tex);
        ship_shadow.set_shader(ssh);

        let mut planet_sphere = LoadModelFromMesh(GenMeshSphere(1.0, 12, 18));
        planet_sphere.set_shader(wsh);

        let cube = LoadModelFromMesh(GenMeshCube(1.0, 1.0, 1.0));
        let cone = LoadModelFromMesh(GenMeshCone(0.5, 1.0, 6));
        let disc = LoadModelFromMesh(GenMeshCylinder(1.0, 1.0, 8));
        let sphere_sm = LoadModelFromMesh(GenMeshSphere(1.0, 6, 8));

        let core_cam = ferripak::camera_mode();
        Self {
            world_sh,
            slice_sh,
            materials,
            ship_stack,
            ship_shadow,
            planet_sphere,
            cube,
            cone,
            disc,
            sphere_sm,
            world_meshes: None,
            particles: Vec::new(),
            hit_flash: 0.0,
            wide_cam: core_cam == Some(CameraMode::Wide),
            last_core_cam: core_cam,
            rng: 0x9E37_79B9,
        }
    }

    fn draw(&mut self, frame: &FrameView<'_>) {
        let core_cam = ferripak::camera_mode();
        if core_cam != self.last_core_cam {
            self.last_core_cam = core_cam;
            self.wide_cam = core_cam == Some(CameraMode::Wide);
        }
        if frame.select_pressed && frame.screen == Screen::Race {
            self.wide_cam = !self.wide_cam;
        }
        self.hit_flash = (self.hit_flash - 0.035).max(0.0);

        // Rebuild static track meshes only when track seed changes.
        if let Some(track) = frame.race_track {
            let need = self.world_meshes.as_ref().is_none_or(|m| m.seed != track.seed);
            if need {
                if let Some(old) = self.world_meshes.take() {
                    old.unload();
                }
                self.world_meshes = Some(WorldMeshes::build(track, self.world_sh.shader, &self.materials));
                self.particles.clear();
            }
        }

        if let Some(snap) = &frame.race {
            self.observe_events(snap);
        }
        self.step_particles();

        BeginDrawing();
        match frame.screen {
            Screen::Hangar => self.draw_hangar(frame),
            Screen::Race => self.draw_race(frame),
            Screen::Results => self.draw_results(frame),
        }
        EndDrawing();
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
                    }
                    self.spawn_burst(origin, 14, Color { r: 255, g: 196, b: 92, a: 255 }, 0.14);
                }
                EventKind::Destroyed => {
                    if r.is_local {
                        self.hit_flash = 1.0;
                    }
                    let col = Color::hex(SHIPS[r.ship].color);
                    self.spawn_burst(origin, 26, Color { r: 255, g: 132, b: 48, a: 255 }, 0.22);
                    self.spawn_burst(origin, 12, col, 0.18);
                }
                EventKind::Boost => {
                    self.spawn_burst(origin, 10, Color { r: 110, g: 242, b: 255, a: 255 }, 0.12);
                }
                _ => {}
            }
        }
        if snap.tick.is_multiple_of(3) {
            for r in &snap.racers {
                if r.respawn <= 0.0 && r.hull > 0.0 && r.hull < 55.0 {
                    let rear = r.position - Vec2::from_angle(r.angle) * (VEHICLE_SCALE * 0.18);
                    let pos = to_world(rear, VEHICLE_SCALE * 0.14);
                    let vx = (self.rand() - 0.5) * 0.04;
                    let vy = 0.03 + self.rand() * 0.02;
                    let vz = (self.rand() - 0.5) * 0.04;
                    self.particles.push(Particle {
                        pos,
                        vel: vec3(vx, vy, vz),
                        life: 0.55,
                        max_life: 0.55,
                        size: 0.14,
                        color: Color { r: 108, g: 114, b: 124, a: 170 },
                    });
                }
            }
        }
        if self.particles.len() > 140 {
            let drain = self.particles.len() - 140;
            self.particles.drain(0..drain);
        }
    }

    fn spawn_burst(&mut self, origin: Vector3, count: usize, color: Color, speed: f32) {
        for _ in 0..count {
            let a = self.rand() * TAU;
            let spd = speed * (0.35 + self.rand() * 0.85);
            let up = 0.03 + self.rand() * 0.08;
            let life = 0.30 + self.rand() * 0.25;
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
            p.pos.y = (p.pos.y + p.vel.y).max(0.02);
            p.pos.z += p.vel.z;
            p.vel.y -= 0.004;
            p.life -= slipstream_ecs::STEP;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn draw_hangar(&self, frame: &FrameView<'_>) {
        ClearBackground(Color { r: 10, g: 20, b: 32, a: 255 });
        let t = frame.frame as f32 / 60.0;
        let cam = Camera3D {
            position: vec3(-0.7, 1.55, 3.6),
            target: vec3(-0.48, 0.22, 0.0),
            up: UP,
            fovy: 38.0,
            projection: CAMERA_PERSPECTIVE,
        };
        BeginMode3D(cam);
        // Static-VBO turntable discs (zero immediate-mode rlgl flushes!).
        DrawModelEx(self.disc, vec3(0.0, -0.10, 0.0), UP, 0.0, vec3(1.52, 0.10, 1.52), Color { r: 18, g: 38, b: 54, a: 255 });
        DrawModelEx(self.disc, vec3(0.0, -0.005, 0.0), UP, 0.0, vec3(1.26, 0.03, 1.26), Color { r: 40, g: 182, b: 180, a: 210 });
        DrawModelEx(self.disc, vec3(0.0, 0.015, 0.0), UP, 0.0, vec3(1.15, 0.02, 1.15), Color { r: 13, g: 30, b: 43, a: 255 });

        let bob = (t * 2.1).sin() * 0.04;
        let yaw = -0.55 + t * 0.42;
        self.draw_stacked_ship_hull(
            vec3(0.0, 0.08 + bob, 0.0),
            yaw,
            0.0,
            frame.pick,
            1.25,
            100.0,
            t * 8.0,
            false,
            255,
            cam.position,
            [0.04, 0.08, 0.13],
            [20.0, 80.0],
        );
        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        self.draw_ship_exhaust(vec3(0.0, 0.08 + bob, 0.0), yaw, 0.0, frame.pick, 1.25, 0.55, 0.0, t * 8.0);
        rlEnableDepthMask();
        EndBlendMode();
        EndMode3D();

        begin_virtual_2d();
        hud::draw_hangar_ui(frame, "RAYLIB STACKED-SPRITE");
        end_virtual_2d();
    }

    fn draw_results(&self, frame: &FrameView<'_>) {
        ClearBackground(Color { r: 9, g: 14, b: 25, a: 255 });
        let Some(res) = frame.results else { return };
        let t = res.celebration_secs;
        let cam = Camera3D {
            position: vec3(-0.6, 1.45, 3.5),
            target: vec3(0.55, 0.25, 0.0),
            up: UP,
            fovy: 38.0,
            projection: CAMERA_PERSPECTIVE,
        };
        BeginMode3D(cam);
        let accent = if res.local_won {
            Color { r: 255, g: 211, b: 117, a: 230 }
        } else {
            Color { r: 117, g: 220, b: 244, a: 230 }
        };
        DrawModelEx(self.disc, vec3(-0.2, -0.13, 0.0), UP, 0.0, vec3(1.42, 0.14, 1.42), Color { r: 22, g: 36, b: 56, a: 255 });
        DrawModelEx(self.disc, vec3(-0.2, 0.005, 0.0), UP, 0.0, vec3(1.14, 0.03, 1.14), accent);
        let ship_pos = vec3(-0.2, 0.14 + (t * 2.5).sin() * 0.05, 0.0);
        let yaw = -0.4 + t * 0.65;
        self.draw_stacked_ship_hull(
            ship_pos,
            yaw,
            0.0,
            res.winner_ship,
            1.15,
            100.0,
            t * 10.0,
            false,
            255,
            cam.position,
            [0.04, 0.06, 0.10],
            [20.0, 80.0],
        );
        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        self.draw_ship_exhaust(ship_pos, yaw, 0.0, res.winner_ship, 1.15, 0.75, 0.2, t * 10.0);
        rlEnableDepthMask();
        EndBlendMode();
        EndMode3D();

        begin_virtual_2d();
        hud::draw_results_ui(res, frame.player_name);
        end_virtual_2d();
    }

    fn draw_race(&self, frame: &FrameView<'_>) {
        let (Some(track), Some(snap), Some(meshes)) =
            (frame.race_track, frame.race.as_ref(), self.world_meshes.as_ref())
        else {
            return;
        };
        let pal = biome_palette(meshes.biome);
        ClearBackground(pal.sky_top);

        let follow = snap
            .racers
            .iter()
            .find(|r| r.is_local)
            .or_else(|| snap.racers.first());

        let (cam, cam_pos, cam_fwd) = match follow {
            Some(r) => {
                let heading = r.chase_heading();
                let fwd = Vec2::from_angle(heading);
                let dist = VEHICLE_SCALE * if self.wide_cam { 1.18 } else { 0.92 };
                let height = VEHICLE_SCALE * if self.wide_cam { 0.64 } else { 0.48 };
                let eye = to_world(r.position - fwd * dist, height);
                let target = to_world(r.position + fwd * (VEHICLE_SCALE * 0.95), VEHICLE_SCALE * 0.16);
                let cam = Camera3D {
                    position: eye,
                    target,
                    up: UP,
                    fovy: if self.wide_cam { 56.0 } else { 52.0 },
                    projection: CAMERA_PERSPECTIVE,
                };
                (cam, eye, vec3(fwd.x, 0.0, fwd.y))
            }
            None => {
                let cam = Camera3D {
                    position: vec3(0.0, 40.0, 40.0),
                    target: vec3(0.0, 0.0, 0.0),
                    up: UP,
                    fovy: 50.0,
                    projection: CAMERA_PERSPECTIVE,
                };
                (cam, cam.position, vec3(0.0, 0.0, -1.0))
            }
        };

        BeginMode3D(cam);
        self.set_world_uniforms(cam_pos, pal.sky_horizon, pal.fog_range);

        // Front-to-back opaque draw order lets Pi 3 VC4 Early-Z skip covered ground & sky pixels!
        // 1. Visible ships (closest to camera!).
        let unit = VEHICLE_SCALE * 0.21 * SCALE;
        for r in &snap.racers {
            if r.respawn > 0.0 {
                continue;
            }
            let pos = to_world(r.position, 0.0);
            if !r.is_local && !is_visible_cone(pos, cam_pos, cam_fwd, 125.0) {
                continue;
            }
            let alpha = if r.protection > 0.0 && (snap.tick / 5).is_multiple_of(2) {
                190
            } else {
                255
            };
            self.draw_stacked_ship_hull(
                pos,
                r.angle,
                r.bank_angle(),
                r.ship,
                unit,
                r.hull,
                snap.tick as f32 * 0.45 + r.ship as f32,
                r.dnf,
                alpha,
                cam_pos,
                pal.sky_horizon,
                pal.fog_range,
            );
        }

        // 2. Road asphalt, boost pads, markings, barriers, static landmarks.
        if let Some(m) = meshes.asphalt {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &1.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.15f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        if let Some(m) = meshes.markings {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &0.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.35f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        if let Some(m) = meshes.boost_pads {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &0.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.9f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        if let Some(m) = meshes.barriers {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &1.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.0f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        if let Some(m) = meshes.barrier_trim {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &0.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &1.0f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &1.0f32);
        SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.0f32);
        for chunk in &meshes.scenery_chunks {
            let dx = chunk.center.x - cam_pos.x;
            let dz = chunk.center.z - cam_pos.z;
            if dx * cam_fwd.x + dz * cam_fwd.z < -chunk.radius {
                continue;
            }
            if let Some(m) = chunk.stone {
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
            if let Some(m) = chunk.metal {
                DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
            }
        }

        // 3. Dynamic animated prop parts, boost chevrons, pickups, solid projectiles (cone-culled).
        self.draw_dynamic_props(meshes, cam_pos, cam_fwd, snap.tick);
        for &pad in frame.boost_pads {
            if is_visible_cone(to_world(pad, 2.6), cam_pos, cam_fwd, 110.0) {
                self.draw_boost_pad_chevrons(track, pad, snap.tick);
            }
        }
        for pk in &snap.pickups {
            if is_visible_cone(to_world(pk.position, 0.0), cam_pos, cam_fwd, 110.0) {
                self.draw_pickup(pk, snap.tick);
            }
        }
        for pr in &snap.projectiles {
            self.draw_projectile_solid(pr, snap.tick);
        }

        // 4. Background ground & sky LAST so hardware Early-Z skips all covered ocean/sky pixels!
        if let Some(m) = meshes.ground {
            SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &1.0f32);
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.25f32);
            DrawModel(m, Vector3::default(), 1.0, Color::WHITE);
        }
        rlDisableDepthMask();
        SetShaderValue(self.world_sh.shader, self.world_sh.tex_mix, &0.0f32);
        SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &1.0f32);
        SetShaderValue(self.world_sh.shader, self.world_sh.fog_range, &[500.0f32, 900.0]);
        if let Some(dome) = meshes.sky_dome {
            rlDisableBackfaceCulling();
            DrawModel(dome, vec3(cam_pos.x, 0.0, cam_pos.z), 1.0, Color::WHITE);
            rlEnableBackfaceCulling();
        }
        SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &0.0f32);
        let planet_world = vec3(
            cam_pos.x + pal.planet_pos.x,
            cam_pos.y + pal.planet_pos.y,
            cam_pos.z + pal.planet_pos.z,
        );
        DrawModel(self.planet_sphere, planet_world, pal.planet_radius, pal.planet_color);
        if let Some(stars) = meshes.stars_model {
            SetShaderValue(self.world_sh.shader, self.world_sh.unlit, &1.0f32);
            rlDisableBackfaceCulling();
            DrawModel(stars, cam_pos, 1.0, Color::WHITE);
            rlEnableBackfaceCulling();
        }
        rlEnableDepthMask();

        // 5. Single batched additive pass: visible ship exhausts, pulse waves & particles.
        let vmax = snap.settings.vmax();
        BeginBlendMode(BLEND_ADDITIVE);
        rlDisableDepthMask();
        for r in &snap.racers {
            if r.respawn > 0.0 {
                continue;
            }
            let pos = to_world(r.position, 0.0);
            if !r.is_local && !is_visible_cone(pos, cam_pos, cam_fwd, 125.0) {
                continue;
            }
            self.draw_ship_exhaust(
                pos,
                r.angle,
                r.bank_angle(),
                r.ship,
                unit,
                r.velocity.len() / vmax,
                boost_strength(r.boost),
                snap.tick as f32 * 0.45 + r.ship as f32,
            );
        }
        for pr in &snap.projectiles {
            if pr.weapon == Weapon::Pulse {
                let pos = to_world(pr.position, VEHICLE_SCALE * 0.06);
                let yaw = -pr.angle.to_degrees();
                rlPushMatrix();
                rlTranslatef(pos.x, pos.y + 0.08, pos.z);
                rlRotatef(yaw, 0.0, 1.0, 0.0);
                rlRotatef(-90.0, 0.0, 0.0, 1.0);
                DrawModelEx(
                    self.cone,
                    Vector3::default(),
                    UP,
                    0.0,
                    vec3(4.5, 6.8, 1.2),
                    Color { r: 80, g: 224, b: 255, a: 110 },
                );
                rlPopMatrix();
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

        let badge = if self.wide_cam { "CAM: WIDE" } else { "CAM: CHASE" };
        begin_virtual_2d();
        hud::draw_race_hud(track, snap, frame.paused, self.hit_flash, badge, frame.player_name);
        end_virtual_2d();
    }

    fn set_world_uniforms(&self, eye: Vector3, fog_color: [f32; 3], fog_range: [f32; 2]) {
        let s = &self.world_sh;
        SetShaderValue(s.shader, s.eye_pos, &[eye.x, eye.y, eye.z]);
        SetShaderValue(s.shader, s.fog_color, &fog_color);
        SetShaderValue(s.shader, s.fog_range, &fog_range);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_stacked_ship_hull(
        &self,
        pos: Vector3,
        angle: f32,
        bank: f32,
        ship: usize,
        unit: f32,
        hull: f32,
        phase: f32,
        grey: bool,
        alpha: u8,
        eye: Vector3,
        fog_color: [f32; 3],
        fog_range: [f32; 2],
    ) {
        let ship = ship % SHIPS.len();
        let col = (ship % 2) as f32;
        let row = (ship / 2) as f32;
        let rect = [col * 0.5, row * 0.25 + 4.0 / 256.0, 0.5, 56.0 / 256.0];
        let pulse = phase.sin() * 0.5 + 0.5;
        let s = &self.slice_sh;
        SetShaderValue(s.shader, s.eye_pos, &[eye.x, eye.y, eye.z]);
        SetShaderValue(s.shader, s.ship_rect, &rect);
        SetShaderValue(s.shader, s.fog_color, &fog_color);
        SetShaderValue(s.shader, s.fog_range, &fog_range);
        SetShaderValue(s.shader, s.hull, &hull);
        SetShaderValue(s.shader, s.pulse, &pulse);
        SetShaderValue(s.shader, s.bank, &bank);
        SetShaderValue(s.shader, s.grey, &if grey { 1.0f32 } else { 0.0 });

        let yaw_deg = -angle.to_degrees();
        let bank_deg = bank.to_degrees();
        let tint = Color { r: 255, g: 255, b: 255, a: alpha };

        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlTranslatef(pos.x, pos.y + 0.025, pos.z);
        rlRotatef(yaw_deg, 0.0, 1.0, 0.0);
        rlScalef(unit, unit, unit);
        DrawModel(self.ship_shadow, Vector3::default(), 1.0, Color { r: 0, g: 7, b: 15, a: 75 });
        rlPopMatrix();

        rlPushMatrix();
        rlTranslatef(pos.x, pos.y + HOVER_HEIGHT * unit, pos.z);
        rlRotatef(yaw_deg, 0.0, 1.0, 0.0);
        rlRotatef(bank_deg, 1.0, 0.0, 0.0);
        rlScalef(unit, unit, unit);
        DrawModel(self.ship_stack, Vector3::default(), 1.0, tint);
        rlPopMatrix();
        rlEnableBackfaceCulling();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ship_exhaust(
        &self,
        pos: Vector3,
        angle: f32,
        bank: f32,
        ship: usize,
        unit: f32,
        speed_ratio: f32,
        turbo: f32,
        phase: f32,
    ) {
        let ship = ship % SHIPS.len();
        let pulse = phase.sin() * 0.5 + 0.5;
        let heat = exhaust_color(speed_ratio);
        let thrust = speed_ratio.min(TURBO_SPEED) + turbo * 0.55;
        let flame_len = 0.14 + thrust * (0.28 + pulse * 0.05);
        let nozzle_y = 0.072;

        rlPushMatrix();
        rlTranslatef(pos.x, pos.y + HOVER_HEIGHT * unit, pos.z);
        rlRotatef(-angle.to_degrees(), 0.0, 1.0, 0.0);
        rlRotatef(bank.to_degrees(), 1.0, 0.0, 0.0);
        rlScalef(unit, unit, unit);
        for side in [-1.0f32, 1.0] {
            let z = ENGINE_SPREAD[ship] * side;
            rlPushMatrix();
            rlTranslatef(-0.96, nozzle_y, z);
            rlRotatef(90.0, 0.0, 0.0, 1.0);
            DrawModelEx(self.cone, Vector3::default(), UP, 0.0, vec3(0.095, flame_len, 0.095), Color { a: 230, ..heat });
            if turbo > 0.05 {
                let fa = (turbo * 165.0) as u8;
                DrawModelEx(
                    self.cone,
                    vec3(0.0, 0.0, 0.025 * side),
                    UP,
                    0.0,
                    vec3(0.11, flame_len * 1.25, 0.11),
                    if side < 0.0 {
                        Color { r: 255, g: 48, b: 164, a: fa }
                    } else {
                        Color { r: 40, g: 235, b: 255, a: fa }
                    },
                );
            }
            rlPopMatrix();
        }
        rlPopMatrix();
    }

    fn draw_boost_pad_chevrons(&self, track: &Track, center: Vec2, tick: u64) {
        let dir = track.tangent(center);
        let pos = to_world(center, 2.6);
        let rad = PAD_RADIUS * SCALE;
        let yaw_deg = -dir.y.atan2(dir.x).to_degrees();
        let active = (tick / 6) % 3;
        rlPushMatrix();
        rlTranslatef(pos.x, pos.y, pos.z);
        rlRotatef(yaw_deg, 0.0, 1.0, 0.0);
        for k in 0..3 {
            let x = (k as f32 - 1.0) * rad * 0.48;
            let col = if active == k {
                Color { r: 230, g: 255, b: 255, a: 255 }
            } else {
                Color { r: 48, g: 185, b: 226, a: 235 }
            };
            DrawModelEx(self.cube, vec3(x, 0.0, 0.0), UP, 0.0, vec3(rad * 0.22, 0.02, rad * 0.72), col);
        }
        rlPopMatrix();
    }

    fn draw_pickup(&self, pk: &PickupNode, tick: u64) {
        let pos = to_world(pk.position, 0.0);
        let ready = pk.cooldown <= 0.0;
        DrawModelEx(
            self.disc,
            vec3(pos.x, 0.015, pos.z),
            UP,
            0.0,
            vec3(0.34, 0.02, 0.34),
            Color { r: 48, g: 224, b: 208, a: if ready { 135 } else { 40 } },
        );
        if ready {
            let spin = (tick as f32 * 2.6) % 360.0;
            let bob = (tick as f32 * 0.09).sin() * 0.08;
            rlPushMatrix();
            rlTranslatef(pos.x, 0.42 + bob, pos.z);
            rlRotatef(spin, 0.0, 1.0, 0.0);
            rlRotatef(45.0, 1.0, 0.0, 1.0);
            DrawModel(self.cube, Vector3::default(), 0.34, Color { r: 106, g: 255, b: 232, a: 240 });
            rlPopMatrix();
        }
    }

    fn draw_projectile_solid(&self, pr: &ProjectileNode, tick: u64) {
        let pos = to_world(pr.position, VEHICLE_SCALE * 0.06);
        match pr.weapon {
            Weapon::Seeker => {
                DrawModel(self.sphere_sm, pos, 0.14, Color { r: 255, g: 76, b: 44, a: 255 });
                DrawModel(self.sphere_sm, pos, 0.07, Color { r: 255, g: 242, b: 205, a: 255 });
            }
            Weapon::Mine => {
                let blink = (tick / 8).is_multiple_of(2);
                DrawModelEx(self.disc, vec3(pos.x, 0.01, pos.z), UP, 0.0, vec3(0.30, 0.08, 0.30), Color { r: 48, g: 34, b: 36, a: 255 });
                DrawModel(
                    self.sphere_sm,
                    vec3(pos.x, 0.12, pos.z),
                    0.12,
                    if blink {
                        Color { r: 255, g: 64, b: 48, a: 255 }
                    } else {
                        Color { r: 255, g: 196, b: 48, a: 255 }
                    },
                );
            }
            Weapon::Pulse => {}
        }
    }

    fn draw_dynamic_props(&self, meshes: &WorldMeshes, cam_pos: Vector3, cam_fwd: Vector3, tick: u64) {
        let blink_on = (tick % 60) < 40;
        let beacon_col = Color { r: 196, g: 255, b: 244, a: if blink_on { 255 } else { 130 } };
        for prop in &meshes.dynamic_props {
            let p3 = to_world(prop.position, 0.0);
            if !is_visible_cone(p3, cam_pos, cam_fwd, 115.0) {
                continue;
            }
            let h = prop.height * SCALE;
            let r = prop.radius * SCALE;
            match prop.kind {
                DynamicPropKind::Turbine => {
                    let hub = vec3(p3.x, h * 0.85, p3.z);
                    let spin = (tick % 3600) as f32 / 3600.0 * 360.0 * 9.0 + prop.angle.to_degrees();
                    rlPushMatrix();
                    rlTranslatef(hub.x, hub.y, hub.z);
                    rlRotatef(-prop.angle.to_degrees(), 0.0, 1.0, 0.0);
                    rlRotatef(spin, 0.0, 0.0, 1.0);
                    for i in 0..3 {
                        rlPushMatrix();
                        rlRotatef(i as f32 * 120.0, 0.0, 0.0, 1.0);
                        DrawModelEx(
                            self.cube,
                            vec3(0.0, r * 0.48, 0.0),
                            UP,
                            0.0,
                            vec3(r * 0.09, r * 0.92, r * 0.04),
                            Color { r: 215, g: 234, b: 228, a: 255 },
                        );
                        rlPopMatrix();
                    }
                    rlPopMatrix();
                    DrawModel(self.sphere_sm, hub, 0.14, beacon_col);
                }
                DynamicPropKind::Relay => {
                    DrawModel(self.sphere_sm, vec3(p3.x, h * 0.92, p3.z), 0.16, beacon_col);
                }
                DynamicPropKind::Array => {
                    DrawModel(self.sphere_sm, vec3(p3.x, h * 0.78, p3.z), 0.14, beacon_col);
                }
                DynamicPropKind::Habitat => {
                    let hub = vec3(p3.x, h * 0.58, p3.z);
                    let spin = (tick % 3600) as f32 / 3600.0 * 120.0;
                    rlPushMatrix();
                    rlTranslatef(hub.x, hub.y, hub.z);
                    rlRotatef(-prop.angle.to_degrees(), 0.0, 1.0, 0.0);
                    rlRotatef(spin, 0.0, 0.0, 1.0);
                    for i in 0..3 {
                        rlPushMatrix();
                        rlRotatef(i as f32 * 120.0, 0.0, 0.0, 1.0);
                        DrawModelEx(
                            self.cube,
                            vec3(0.0, r * 0.39, 0.0),
                            UP,
                            0.0,
                            vec3(r * 0.06, r * 0.78, r * 0.06),
                            Color { r: 132, g: 174, b: 197, a: 255 },
                        );
                        rlPopMatrix();
                    }
                    rlPopMatrix();
                }
            }
        }
    }
}

/// Builds the 16-layer volumetric sprite stack mesh (only 32 triangles total!).
fn build_slice_stack_model(shader: Shader, color_tex: Texture, height_tex: Texture) -> Model {
    let mut b = MeshBuilder::default();
    let up = vec3(0.0, 1.0, 0.0);
    for s in 0..SLICE_COUNT {
        let level_norm = (s as f32 + 0.5) / SLICE_COUNT as f32;
        let y = level_norm * 24.0 * 0.006;
        let slice_byte = (level_norm * 255.0).round().clamp(1.0, 255.0) as u8;
        let col = [slice_byte, 255, 255, 255];
        b.push_quad(
            (vec3(-1.0, y, -SHIP_HALF_WIDTH), [0.0, 0.0]),
            (vec3(-1.0, y, SHIP_HALF_WIDTH), [0.0, 1.0]),
            (vec3(1.0, y, SHIP_HALF_WIDTH), [1.0, 1.0]),
            (vec3(1.0, y, -SHIP_HALF_WIDTH), [1.0, 0.0]),
            up,
            col,
        );
    }
    let mesh = upload_mesh(&b.positions, &b.normals, &b.texcoords, Some(&b.colors), Some(&b.indices));
    let mut model = LoadModelFromMesh(mesh);
    model.set_shader(shader);
    model.set_texture(MATERIAL_MAP_DIFFUSE, color_tex);
    model.set_texture(MATERIAL_MAP_SPECULAR, height_tex);
    model
}

fn build_shadow_model(shader: Shader, color_tex: Texture, height_tex: Texture) -> Model {
    let mut b = MeshBuilder::default();
    let up = vec3(0.0, 1.0, 0.0);
    // Slice value 0 tells the fragment shader this is the silhouette ground shadow pass.
    let col = [0, 255, 255, 255];
    b.push_quad(
        (vec3(-1.0, 0.0, -SHIP_HALF_WIDTH), [0.0, 0.0]),
        (vec3(-1.0, 0.0, SHIP_HALF_WIDTH), [0.0, 1.0]),
        (vec3(1.0, 0.0, SHIP_HALF_WIDTH), [1.0, 1.0]),
        (vec3(1.0, 0.0, -SHIP_HALF_WIDTH), [1.0, 0.0]),
        up,
        col,
    );
    let mesh = upload_mesh(&b.positions, &b.normals, &b.texcoords, Some(&b.colors), Some(&b.indices));
    let mut model = LoadModelFromMesh(mesh);
    model.set_shader(shader);
    model.set_texture(MATERIAL_MAP_DIFFUSE, color_tex);
    model.set_texture(MATERIAL_MAP_SPECULAR, height_tex);
    model
}

/// Exact Playbit exhaust temperature curve: blue -> cyan -> amber -> red -> near-white at 120%.
fn exhaust_color(speed: f32) -> Color {
    let stops: [(f32, [u8; 3]); 5] = [
        (0.0, [32, 156, 255]),
        (0.6, [64, 205, 255]),
        (0.8, [255, 174, 40]),
        (1.0, [255, 52, 30]),
        (TURBO_SPEED, [250, 250, 255]),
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

/// Distance + FOV cone cull so VC4 skips geometry behind or outside the camera frustum.
fn is_visible_cone(pos: Vector3, eye: Vector3, fwd: Vector3, max_dist: f32) -> bool {
    let dx = pos.x - eye.x;
    let dz = pos.z - eye.z;
    let d2 = dx * dx + dz * dz;
    if d2 > max_dist * max_dist {
        return false;
    }
    let dot = dx * fwd.x + dz * fwd.z;
    if d2 < 18.0 * 18.0 {
        return dot > -10.0;
    }
    dot > 0.0 && dot * dot > 0.16 * d2
}

ferripak::game!(SlipstreamGame);
