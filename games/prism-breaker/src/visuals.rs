use ferripak::Quality;

use crate::gameplay::{GameEvent, GameplaySnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl FxQuality {
    fn from_quality(quality: Quality) -> Self {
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

    fn label(self) -> &'static str {
        match self {
            Self::Low => "FX LOW",
            Self::Medium => "FX MEDIUM",
            Self::High => "FX HIGH",
            Self::Ultra => "FX ULTRA",
        }
    }
}

pub struct Visuals {
    quality: FxQuality,
    last_core_quality: Option<Quality>,
    reduced_motion: bool,
    #[cfg(target_arch = "wasm32")]
    scene: Scene,
}

impl Visuals {
    pub fn new() -> Self {
        let last_core_quality = ferripak::quality();
        let quality = last_core_quality.map_or(FxQuality::High, FxQuality::from_quality);
        Self {
            quality,
            last_core_quality,
            reduced_motion: false,
            #[cfg(target_arch = "wasm32")]
            scene: Scene::new(),
        }
    }

    pub fn sync_quality(&mut self, cycle: bool) -> bool {
        let previous = self.quality;
        let core_quality = ferripak::quality();
        if core_quality != self.last_core_quality {
            self.quality = core_quality.map_or(FxQuality::High, FxQuality::from_quality);
            self.last_core_quality = core_quality;
        } else if cycle {
            self.quality = self.quality.next();
        }
        self.quality != previous
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.reduced_motion = !self.reduced_motion;
        #[cfg(target_arch = "wasm32")]
        if self.reduced_motion {
            self.scene.clear_camera_motion();
        }
    }

    pub fn reset(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.scene.reset_effects();
    }

    pub fn draw(&mut self, gameplay: &GameplaySnapshot, events: &[GameEvent], camera_frozen: bool) {
        #[cfg(target_arch = "wasm32")]
        self.scene.draw(
            gameplay,
            events,
            self.quality,
            self.reduced_motion,
            camera_frozen,
        );

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (
                gameplay,
                events,
                self.quality.label(),
                self.reduced_motion,
                camera_frozen,
            );
            ferripak::gpu::clear([8.0 / 255.0, 12.0 / 255.0, 28.0 / 255.0, 1.0]);
        }
    }
}

fn effective_chase_camera(core_mode: Option<ferripak::CameraMode>, game_chase: bool) -> bool {
    match core_mode {
        Some(ferripak::CameraMode::Chase) => true,
        Some(ferripak::CameraMode::Wide) => false,
        None => game_chase,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_camera_option_overrides_the_game_toggle() {
        assert!(effective_chase_camera(
            Some(ferripak::CameraMode::Chase),
            false
        ));
        assert!(!effective_chase_camera(
            Some(ferripak::CameraMode::Wide),
            true
        ));
        assert!(effective_chase_camera(None, true));
        assert!(!effective_chase_camera(None, false));
    }
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use std::{
        collections::VecDeque,
        ffi::CStr,
        fmt::{self, Write as _},
    };

    use raylib::*;

    use crate::gameplay::{GameEvent, GameEventKind, GameState, GameplaySnapshot};

    use super::{FxQuality, effective_chase_camera};

    unsafe extern "C" {
        #[link_name = "UnloadShader"]
        fn unload_shader(shader: Shader);
    }

    const UP: Vector3 = vec3(0.0, 1.0, 0.0);
    const PARTICLE_LIMIT: usize = 64;
    const INK: Color = Color::hex(0xf0f6ff);
    const REFLECTION_OPACITY: f32 = 0.68;
    const HIGH_FLOOR_ALPHA: u8 = 190;

    pub struct Scene {
        lit_cube: LitProgram,
        lit_sphere: LitProgram,
        lit_crystal: LitProgram,
        lit_detail_sphere: LitProgram,
        lit_detail_crystal: LitProgram,
        cube: Model,
        sphere: Model,
        crystal: Model,
        detail_sphere: Model,
        detail_crystal: Model,
        shadow: Model,
        shadow_valid: bool,
        shadow_program: Shader,
        bright: Shader,
        bright_texel: i32,
        blur: Shader,
        blur_direction: i32,
        grade: Shader,
        grade_valid: bool,
        picture: RenderTexture,
        quarter: Bloom,
        half: Bloom,
        target_size: (i32, i32),
        particles: Vec<Particle>,
        trails: VecDeque<(u32, [f32; 3])>,
        camera_x: f32,
        camera_z: f32,
        camera_velocity_x: f32,
        camera_velocity_z: f32,
        shake_strength: f32,
        shake_duration: u8,
        shake_remaining: u8,
        flash_orb: u32,
        flash_frames: u8,
        seed: u32,
        fallback_reported: bool,
    }

    struct Bloom {
        a: RenderTexture,
        b: RenderTexture,
    }

    impl Bloom {
        fn new(width: i32, height: i32) -> Self {
            Self {
                a: target(width, height),
                b: target(width, height),
            }
        }

        fn unload(&self) {
            UnloadRenderTexture(self.a);
            UnloadRenderTexture(self.b);
        }

        fn available(&self) -> bool {
            self.a.id != 0 && self.a.texture.id != 0 && self.b.id != 0 && self.b.texture.id != 0
        }
    }

    struct Particle {
        at: [f32; 3],
        velocity: [f32; 3],
        life: f32,
        color: u32,
    }

    struct TextBuffer<const N: usize> {
        bytes: [u8; N],
        length: usize,
    }

    impl<const N: usize> TextBuffer<N> {
        fn new() -> Self {
            Self {
                bytes: [0; N],
                length: 0,
            }
        }

        fn as_c_str(&self) -> &CStr {
            CStr::from_bytes_with_nul(&self.bytes[..=self.length])
                .expect("formatted HUD text is a valid C string")
        }
    }

    impl<const N: usize> fmt::Write for TextBuffer<N> {
        fn write_str(&mut self, value: &str) -> fmt::Result {
            let end = self.length + value.len();
            if end >= N {
                return Err(fmt::Error);
            }
            self.bytes[self.length..end].copy_from_slice(value.as_bytes());
            self.length = end;
            Ok(())
        }
    }

    #[derive(Clone, Copy)]
    struct LitProgram {
        shader: Shader,
        valid: bool,
        eye: i32,
        sun: i32,
        orb_position: i32,
        orb_color: i32,
        fog_color: i32,
        fog_range: i32,
        emission: i32,
        metallic: i32,
        grid: i32,
        opacity: i32,
    }

    impl LitProgram {
        fn new() -> Self {
            let shader = LoadShaderFromMemory(Some(LIT_VERTEX), LIT_FRAGMENT);
            let location = |name| GetShaderLocation(shader, name);
            let eye = location(c"eye");
            let sun = location(c"sunDirection");
            let orb_position = location(c"orbPosition");
            let orb_color = location(c"orbColor");
            let fog_color = location(c"fogColor");
            let fog_range = location(c"fogRange");
            let emission = location(c"emission");
            let metallic = location(c"metallic");
            let grid = location(c"gridStrength");
            let opacity = location(c"opacity");
            Self {
                shader,
                valid: [
                    eye,
                    sun,
                    orb_position,
                    orb_color,
                    fog_color,
                    fog_range,
                    emission,
                    metallic,
                    grid,
                    opacity,
                ]
                .into_iter()
                .all(|location| location >= 0),
                eye,
                sun,
                orb_position,
                orb_color,
                fog_color,
                fog_range,
                emission,
                metallic,
                grid,
                opacity,
            }
        }

        fn set_frame(
            &self,
            camera: Camera3D,
            orb: [f32; 3],
            sky: [f32; 3],
            metallic: f32,
            fog_range: [f32; 2],
        ) {
            if !self.valid {
                return;
            }
            set_vec3(
                self.shader,
                self.eye,
                [camera.position.x, camera.position.y, camera.position.z],
            );
            set_vec3(self.shader, self.sun, [-0.45, 0.82, 0.35]);
            set_vec3(self.shader, self.orb_position, orb);
            set_vec3(self.shader, self.orb_color, [1.0, 0.63, 0.22]);
            set_vec3(self.shader, self.fog_color, sky);
            SetShaderValue(self.shader, self.fog_range, &fog_range);
            SetShaderValue(self.shader, self.metallic, &metallic);
            SetShaderValue(self.shader, self.grid, &0.78f32);
            SetShaderValue(self.shader, self.opacity, &1.0f32);
        }

        fn set_emission(&self, value: f32) {
            if self.valid {
                SetShaderValue(self.shader, self.emission, &value);
            }
        }

        fn set_opacity(&self, value: f32) {
            if self.valid {
                SetShaderValue(self.shader, self.opacity, &value);
            }
        }
    }

    impl Scene {
        pub fn new() -> Self {
            let lit_cube = LitProgram::new();
            let lit_sphere = LitProgram::new();
            let lit_crystal = LitProgram::new();
            let lit_detail_sphere = LitProgram::new();
            let lit_detail_crystal = LitProgram::new();
            let model = |mesh, program: &LitProgram| {
                let mut model = LoadModelFromMesh(mesh);
                if program.valid {
                    model.set_shader(program.shader);
                }
                model
            };
            let (width, height) = screen_size();
            let bright = LoadShaderFromMemory(None, BRIGHT);
            let blur = LoadShaderFromMemory(None, BLUR);
            let grade = LoadShaderFromMemory(None, GRADE);
            let shadow_program = LoadShaderFromMemory(Some(SHADOW_VERTEX), SHADOW_FRAGMENT);
            let shadow_valid = GetShaderLocation(shadow_program, c"mvp") >= 0;
            let bright_texel = GetShaderLocation(bright, c"texel");
            let blur_direction = GetShaderLocation(blur, c"direction");
            let grade_valid = GetShaderLocation(grade, c"texture0") >= 0;

            Self {
                lit_cube,
                lit_sphere,
                lit_crystal,
                lit_detail_sphere,
                lit_detail_crystal,
                cube: model(GenMeshCube(1.0, 1.0, 1.0), &lit_cube),
                sphere: model(GenMeshSphere(0.45, 8, 12), &lit_sphere),
                crystal: model(GenMeshCylinder(0.5, 0.55, 6), &lit_crystal),
                detail_sphere: model(GenMeshSphere(0.45, 24, 36), &lit_detail_sphere),
                detail_crystal: model(GenMeshCylinder(0.5, 0.55, 10), &lit_detail_crystal),
                shadow: {
                    let mut shadow = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
                    if shadow_valid {
                        shadow.set_shader(shadow_program);
                    }
                    shadow
                },
                shadow_valid,
                shadow_program,
                bright_texel,
                bright,
                blur_direction,
                blur,
                grade,
                grade_valid,
                picture: target(width, height),
                quarter: Bloom::new(width / 4, height / 4),
                half: Bloom::new(width / 2, height / 2),
                target_size: (width, height),
                particles: Vec::with_capacity(PARTICLE_LIMIT),
                trails: VecDeque::with_capacity(64),
                camera_x: 0.0,
                camera_z: 0.0,
                camera_velocity_x: 0.0,
                camera_velocity_z: 0.0,
                shake_strength: 0.0,
                shake_duration: 0,
                shake_remaining: 0,
                flash_orb: 0,
                flash_frames: 0,
                seed: 0x6d2b_79f5,
                fallback_reported: false,
            }
        }

        pub fn reset_effects(&mut self) {
            self.particles.clear();
            self.trails.clear();
            self.clear_camera_motion();
            self.flash_frames = 0;
        }

        pub fn clear_camera_motion(&mut self) {
            self.camera_velocity_x = 0.0;
            self.camera_velocity_z = 0.0;
            self.shake_strength = 0.0;
            self.shake_duration = 0;
            self.shake_remaining = 0;
        }

        pub fn draw(
            &mut self,
            frame: &GameplaySnapshot,
            events: &[GameEvent],
            requested: FxQuality,
            reduced_motion: bool,
            camera_frozen: bool,
        ) {
            for event in events {
                self.event_effect(event, requested, frame, reduced_motion);
            }
            self.move_particles();
            self.update_trails(frame, requested);

            self.resize_targets();
            let active = self.active_quality(requested);
            self.limit_particles(particle_limit(requested));
            let fallback = active != requested || !self.lit_ready();
            if fallback && !self.fallback_reported {
                ferripak::trace(&format!(
                    "Prism Breaker FX fallback: requested {}, active {}",
                    requested.label(),
                    active.label()
                ));
                self.fallback_reported = true;
            }
            let camera = self.camera(frame, active, reduced_motion, camera_frozen);
            BeginDrawing();
            if active == FxQuality::Low {
                self.draw_world(frame, camera, active);
            } else {
                BeginTextureMode(self.picture);
                self.draw_world(frame, camera, active);
                EndTextureMode();
                let bloom = if active == FxQuality::Medium {
                    &self.quarter
                } else {
                    &self.half
                };
                self.glow(bloom);
                BeginShaderMode(self.grade);
                blit(
                    self.picture.texture,
                    screen_width(),
                    screen_height(),
                    Color::WHITE,
                );
                EndShaderMode();
                BeginBlendMode(BLEND_ADDITIVE);
                let strength = if active == FxQuality::Ultra { 112 } else { 142 };
                blit(
                    bloom.a.texture,
                    screen_width(),
                    screen_height(),
                    Color {
                        a: strength,
                        ..Color::WHITE
                    },
                );
                EndBlendMode();
            }
            self.draw_hud(frame, requested, active, fallback, reduced_motion);
            EndDrawing();
            if !camera_frozen {
                self.shake_remaining = self.shake_remaining.saturating_sub(1);
            }
            self.flash_frames = self.flash_frames.saturating_sub(1);
        }

        fn active_quality(&self, requested: FxQuality) -> FxQuality {
            let scene_ready = self.picture.id != 0 && self.picture.texture.id != 0;
            let post_ready = self.bright_texel >= 0 && self.blur_direction >= 0 && self.grade_valid;
            let lit_ready = self.lit_ready();
            let medium_ready = scene_ready && post_ready && self.quarter.available() && lit_ready;
            let high_ready = scene_ready && post_ready && self.half.available() && lit_ready;
            match requested {
                FxQuality::Ultra if high_ready && self.shadow_valid => FxQuality::Ultra,
                FxQuality::Ultra if high_ready => FxQuality::High,
                FxQuality::Ultra if medium_ready => FxQuality::Medium,
                FxQuality::High if high_ready => FxQuality::High,
                FxQuality::High if medium_ready => FxQuality::Medium,
                FxQuality::Medium if medium_ready => FxQuality::Medium,
                _ => FxQuality::Low,
            }
        }

        fn lit_ready(&self) -> bool {
            self.lit_cube.valid
                && self.lit_sphere.valid
                && self.lit_crystal.valid
                && self.lit_detail_sphere.valid
                && self.lit_detail_crystal.valid
        }

        fn resize_targets(&mut self) {
            let size = screen_size();
            if size == self.target_size {
                return;
            }
            UnloadRenderTexture(self.picture);
            let old_quarter =
                std::mem::replace(&mut self.quarter, Bloom::new(size.0 / 4, size.1 / 4));
            let old_half = std::mem::replace(&mut self.half, Bloom::new(size.0 / 2, size.1 / 2));
            old_quarter.unload();
            old_half.unload();
            self.picture = target(size.0, size.1);
            self.target_size = size;
        }

        fn camera(
            &mut self,
            frame: &GameplaySnapshot,
            quality: FxQuality,
            reduced_motion: bool,
            camera_frozen: bool,
        ) -> Camera3D {
            let primary = frame.orbs.iter().find(|orb| orb.active);
            let arcade_target_x = primary.map_or(0.0, |orb| orb.x * 0.08).clamp(-1.6, 1.6);
            let arcade_target_z = primary
                .map_or(0.0, |orb| world_z(orb.y) * 0.06)
                .clamp(-0.9, 0.9);
            let chase = effective_chase_camera(ferripak::camera_mode(), frame.dynamic_camera);
            let banking = if reduced_motion {
                0.0
            } else {
                frame.paddle.velocity * 0.35 + primary.map_or(0.0, |orb| orb.vx * 0.15)
            };
            let sweep = if frame.state == GameState::StageClear && !reduced_motion {
                (frame.tick as f32 * 0.045).sin() * 0.85
            } else {
                0.0
            };
            let target_x = if chase {
                primary.map_or(0.0, |orb| orb.x * 0.22).clamp(-2.2, 2.2)
            } else {
                arcade_target_x
            } + banking
                + sweep;
            let target_z = if chase {
                primary
                    .map_or(0.0, |orb| world_z(orb.y) * 0.14)
                    .clamp(-1.5, 1.5)
            } else {
                arcade_target_z
            };
            if !camera_frozen {
                self.camera_velocity_x += (target_x - self.camera_x) * 0.14;
                self.camera_velocity_z += (target_z - self.camera_z) * 0.14;
                self.camera_velocity_x *= 0.68;
                self.camera_velocity_z *= 0.68;
                self.camera_x += self.camera_velocity_x;
                self.camera_z += self.camera_velocity_z;
            }
            let shake = if reduced_motion || self.shake_duration == 0 {
                0.0
            } else {
                let progress = self.shake_remaining as f32 / self.shake_duration as f32;
                let phase = frame.tick as f32 * 2.7;
                (phase.sin() * self.shake_strength * progress).clamp(-0.179, 0.179)
            };
            let tick = frame.tick as f32 / 60.0;
            let showcase = quality == FxQuality::Ultra;
            let distance = if showcase { 30.0 } else { 25.0 };
            Camera3D {
                position: vec3(
                    self.camera_x
                        + if showcase && !reduced_motion {
                            (tick * 0.23).sin() * 0.22
                        } else {
                            0.0
                        }
                        + shake,
                    if showcase { 22.0 } else { 15.0 },
                    distance + self.camera_z + shake * 0.5,
                ),
                target: vec3(self.camera_x, 0.0, self.camera_z),
                up: UP,
                fovy: if showcase { 39.0 } else { 46.0 },
                projection: CAMERA_PERSPECTIVE,
            }
        }

        fn draw_world(&self, frame: &GameplaySnapshot, camera: Camera3D, quality: FxQuality) {
            let (sky, crystal, hot) = stage_palette(frame);
            ClearBackground(Color::hex(sky));
            BeginMode3D(camera);
            let orb = frame.orbs.iter().find(|orb| orb.active);
            let orb_at = orb.map_or([0.0, 0.4, 0.0], |orb| [orb.x, 0.46, world_z(orb.y)]);
            let metallic = if quality == FxQuality::Ultra {
                0.78
            } else {
                0.08
            };
            // The showcase camera is farther from the court than the other presets.
            let fog_range = if quality == FxQuality::Ultra {
                [30.0, 55.0]
            } else {
                [17.0, 34.0]
            };
            for program in self.lit_programs() {
                program.set_frame(camera, orb_at, color_linear(sky), metallic, fog_range);
            }

            self.draw_backdrop(frame, crystal, hot);
            let high_reflection = quality == FxQuality::High
                && matches!(frame.state, GameState::Playing | GameState::StageClear);
            if high_reflection {
                self.draw_mirrored_reflection(frame, crystal, hot);
            }
            self.draw_floor(frame, crystal, high_reflection);
            if quality == FxQuality::Ultra {
                self.draw_reflection(frame);
            }
            self.draw_arena_frame(frame, crystal, hot);
            self.draw_bricks(frame, crystal, quality);
            self.draw_paddle(frame, hot, quality);
            self.draw_orbs(frame, quality, false);
            self.draw_guide(frame, hot);
            self.draw_particles();
            EndMode3D();
        }

        fn draw_backdrop(&self, frame: &GameplaySnapshot, crystal: u32, hot: u32) {
            self.lit_cube.set_emission(0.0);
            self.block(
                vec3(0.0, -0.78, 0.0),
                vec3(23.0, 0.5, 28.0),
                Color::hex(0x080d20),
            );
            let stage_glow = pulse(frame.tick, 0.03);
            for side in [-1.0, 1.0] {
                for index in 0..5 {
                    let z = -7.5 + index as f32 * 4.0;
                    self.block(
                        vec3(side * 9.2, 0.55 + (index % 2) as f32 * 0.35, z),
                        vec3(0.42, 1.2 + (index % 3) as f32 * 0.4, 0.52),
                        Color::hex(0x19223c),
                    );
                    self.lit_cube.set_emission(0.35 + stage_glow);
                    self.block(
                        vec3(side * 8.97, 0.8, z),
                        vec3(0.035, 1.1, 0.065),
                        Color::hex(if index % 2 == 0 { crystal } else { hot }),
                    );
                    self.lit_cube.set_emission(0.0);
                }
            }
            for index in 0..7 {
                let x = -6.0 + index as f32 * 2.0;
                let z = world_z(10.8 + (index % 3) as f32 * 0.8);
                self.block(
                    vec3(x, 0.35, z),
                    vec3(0.7, 0.7 + (index % 3) as f32 * 0.25, 0.72),
                    Color::hex(if index % 2 == 0 { 0x202747 } else { 0x15213c }),
                );
            }
        }

        fn draw_floor(&self, frame: &GameplaySnapshot, crystal: u32, reflective: bool) {
            let tinted = matches!(frame.state, GameState::Playing | GameState::StageClear);
            self.lit_cube.set_emission(0.0);
            if reflective {
                BeginBlendMode(BLEND_ALPHA);
            }
            self.block(
                vec3(0.0, -0.14, 0.0),
                vec3(16.65, 0.28, 20.65),
                Color {
                    a: if reflective { HIGH_FLOOR_ALPHA } else { 255 },
                    ..Color::hex(if tinted { 0x192442 } else { 0x111a32 })
                },
            );
            if reflective {
                EndBlendMode();
            }
            self.lit_cube.set_emission(0.34);
            for x in -7..=7 {
                let tint = if x % 2 == 0 { crystal } else { 0x32405f };
                self.block(
                    vec3(x as f32, 0.008, 0.0),
                    vec3(0.012, 0.012, 19.8),
                    Color::hex(tint),
                );
            }
            for z in -9..=9 {
                self.block(
                    vec3(0.0, 0.009, z as f32),
                    vec3(15.8, 0.012, 0.012),
                    Color::hex(if z % 2 == 0 { 0x35405c } else { 0x222d48 }),
                );
            }
            for side in [-1.0, 1.0] {
                self.block(
                    vec3(side * 8.15, 0.035, 0.0),
                    vec3(0.18, 0.12, 20.25),
                    Color::hex(crystal),
                );
            }
            self.lit_cube.set_emission(0.0);
        }

        fn draw_arena_frame(&self, frame: &GameplaySnapshot, crystal: u32, hot: u32) {
            self.lit_cube.set_emission(0.12);
            for side in [-1.0, 1.0] {
                self.block(
                    vec3(side * 8.15, 0.42, 0.0),
                    vec3(0.2, 0.62, 20.4),
                    Color::hex(0x343b5b),
                );
                self.block(
                    vec3(side * 8.23, 0.78, 0.0),
                    vec3(0.055, 0.045, 20.3),
                    Color::hex(crystal),
                );
                for z in [-9.0, -5.0, 0.0, 5.0, 9.0] {
                    self.block(
                        vec3(side * 8.23, 0.15, z),
                        vec3(0.22, 0.3, 0.18),
                        Color::hex(hot),
                    );
                }
            }
            self.block(
                vec3(0.0, 0.4, world_z(10.08)),
                vec3(16.3, 0.55, 0.2),
                Color::hex(0x343b5b),
            );
            self.block(
                vec3(0.0, 0.73, world_z(10.15)),
                vec3(15.9, 0.04, 0.04),
                Color::hex(hot),
            );
            self.block(
                vec3(0.0, 0.28, world_z(-9.55)),
                vec3(15.5, 0.12, 0.12),
                Color::hex(0xe24779),
            );
            if frame.wave.wave == 5 && frame.guardian.segments > 0 {
                let sweep = frame.guardian.ticks_until_sweep as f32 / 180.0;
                self.block(
                    vec3(0.0, 0.17, world_z(7.9)),
                    vec3(14.5 * (1.0 - sweep * 0.22), 0.06, 0.1),
                    Color::hex(0xffbf5c),
                );
            }
            self.lit_cube.set_emission(0.0);
        }

        fn draw_mirrored_reflection(&self, frame: &GameplaySnapshot, crystal: u32, hot: u32) {
            for program in self.lit_programs() {
                program.set_opacity(REFLECTION_OPACITY);
            }
            BeginBlendMode(BLEND_ALPHA);
            rlDisableDepthTest();
            rlDisableDepthMask();
            rlDisableBackfaceCulling();
            rlPushMatrix();
            rlScalef(1.0, -1.0, 1.0);
            self.draw_arena_frame(frame, crystal, hot);
            self.draw_bricks(frame, crystal, FxQuality::High);
            self.draw_paddle(frame, hot, FxQuality::High);
            self.draw_orbs(frame, FxQuality::High, true);
            rlPopMatrix();
            rlEnableBackfaceCulling();
            rlEnableDepthMask();
            rlEnableDepthTest();
            EndBlendMode();
            for program in self.lit_programs() {
                program.set_opacity(1.0);
            }
        }

        fn draw_reflection(&self, frame: &GameplaySnapshot) {
            rlDisableDepthMask();
            for brick in &frame.bricks {
                let column = brick.id as usize % 12;
                let row = brick.id as usize / 12;
                let x = -7.15 + column as f32 * 1.3;
                let z = world_z(1.0 + row as f32 * 0.9);
                let tint = if brick.prism_core {
                    0x31e6dc
                } else if brick.hit_points >= 2 {
                    0xff8a66
                } else {
                    0x6085df
                };
                self.block(
                    vec3(x, 0.018, z),
                    vec3(0.88, 0.012, 0.52),
                    Color {
                        a: 72,
                        ..Color::hex(tint)
                    },
                );
            }
            self.block(
                vec3(frame.paddle.x, 0.022, world_z(-8.2)),
                vec3(2.15, 0.014, 0.25),
                Color {
                    a: 92,
                    ..Color::hex(0x73c8e8)
                },
            );
            for orb in frame.orbs.iter().filter(|orb| orb.active) {
                self.block(
                    vec3(orb.x, 0.026, world_z(orb.y)),
                    vec3(0.58, 0.016, 0.4),
                    Color {
                        a: 115,
                        ..Color::hex(if orb.split {
                            split_color(orb.id)
                        } else {
                            0xffcf68
                        })
                    },
                );
            }
            rlEnableDepthMask();
        }

        fn draw_bricks(&self, frame: &GameplaySnapshot, crystal: u32, quality: FxQuality) {
            let detailed = quality == FxQuality::Ultra;
            for brick in &frame.bricks {
                let column = brick.id as usize % 12;
                let row = brick.id as usize / 12;
                let x = -7.15 + column as f32 * 1.3;
                let z = world_z(1.0 + row as f32 * 0.9);
                let core = brick.prism_core;
                let color = if core {
                    0x31e6dc
                } else if brick.hit_points >= 2 {
                    0xff8a66
                } else if row % 2 == 0 {
                    crystal
                } else {
                    0x6085df
                };
                let y = if core { 0.48 } else { 0.35 };
                if detailed && core {
                    self.shadow(
                        vec3(x, 0.012, z),
                        vec3(1.0, 1.0, 0.78),
                        Color {
                            a: 84,
                            ..Color::BLACK
                        },
                    );
                    self.lit_detail_crystal.set_emission(0.28);
                    DrawModelEx(
                        self.detail_crystal,
                        vec3(x, y, z),
                        UP,
                        (frame.tick as f32 * 0.55 + brick.id as f32 * 13.0).sin() * 5.0,
                        vec3(0.78, 0.88, 0.7),
                        Color::hex(color),
                    );
                    self.lit_detail_crystal.set_emission(0.0);
                    self.block(
                        vec3(x, y + 0.38, z),
                        vec3(0.18, 0.34, 0.18),
                        Color::hex(0xc9ffff),
                    );
                } else if core {
                    self.lit_crystal.set_emission(0.28);
                    DrawModelEx(
                        self.crystal,
                        vec3(x, y, z),
                        UP,
                        45.0,
                        vec3(0.8, 0.82, 0.72),
                        Color::hex(color),
                    );
                    self.lit_crystal.set_emission(0.0);
                } else {
                    self.block(vec3(x, y, z), vec3(1.13, 0.56, 0.68), Color::hex(color));
                    self.block(
                        vec3(x, y + 0.292, z),
                        vec3(0.98, 0.025, 0.035),
                        Color::hex(if brick.hit_points >= 2 {
                            0xffd0a1
                        } else {
                            0xc3ddff
                        }),
                    );
                }
                if core {
                    for side in [-1.0, 1.0] {
                        line3(
                            vec3(x, y + 0.38, z),
                            vec3(x + side * 0.39, y + 0.02, z - 0.28),
                            Color::hex(0xb7fffd),
                        );
                        line3(
                            vec3(x, y + 0.38, z),
                            vec3(x + side * 0.39, y + 0.02, z + 0.28),
                            Color::hex(0xb7fffd),
                        );
                    }
                }
                for hp in 0..brick.hit_points.min(3) {
                    self.block(
                        vec3(x - 0.38 + hp as f32 * 0.18, y + 0.36, z - 0.26),
                        vec3(0.09, 0.07, 0.07),
                        Color::hex(if core { 0xe9ffff } else { 0xffe6a1 }),
                    );
                }
            }
        }

        fn draw_paddle(&self, frame: &GameplaySnapshot, color: u32, quality: FxQuality) {
            let x = frame.paddle.x;
            let detailed = quality == FxQuality::Ultra;
            if detailed {
                self.shadow(
                    vec3(x, 0.012, world_z(-8.2)),
                    vec3(2.9, 1.0, 0.8),
                    Color {
                        a: 100,
                        ..Color::BLACK
                    },
                );
            }
            self.lit_cube.set_emission(0.22);
            self.block(
                vec3(x, 0.34, world_z(-8.2)),
                vec3(2.5, 0.48, 0.46),
                Color::hex(if detailed { 0xc8d7f0 } else { 0x8bc4e9 }),
            );
            if detailed {
                self.block(
                    vec3(x, 0.61, world_z(-8.2)),
                    vec3(1.94, 0.12, 0.48),
                    Color::hex(color),
                );
                self.block(
                    vec3(x - 1.04, 0.34, world_z(-8.2)),
                    vec3(0.26, 0.62, 0.62),
                    Color::hex(0xd7e9f4),
                );
                self.block(
                    vec3(x + 1.04, 0.34, world_z(-8.2)),
                    vec3(0.26, 0.62, 0.62),
                    Color::hex(0xd7e9f4),
                );
                for side in [-1.0, 1.0] {
                    self.lit_detail_crystal.set_emission(0.22);
                    DrawModelEx(
                        self.detail_crystal,
                        vec3(x + side * 0.82, 0.7, world_z(-8.2)),
                        UP,
                        0.0,
                        vec3(0.14, 0.3, 0.14),
                        Color::hex(color),
                    );
                }
                self.lit_detail_crystal.set_emission(0.0);
            } else {
                self.block(
                    vec3(x, 0.61, world_z(-8.2)),
                    vec3(1.9, 0.1, 0.12),
                    Color::hex(color),
                );
            }
            self.lit_cube.set_emission(0.0);
        }

        fn draw_orbs(&self, frame: &GameplaySnapshot, quality: FxQuality, reflected: bool) {
            let detailed = quality == FxQuality::Ultra;
            for orb in frame.orbs.iter().filter(|orb| orb.active) {
                let position = [orb.x, 0.55, world_z(orb.y)];
                let flashed = self.flash_frames > 0 && self.flash_orb == orb.id;
                let tint = if flashed {
                    0xffffff
                } else if orb.split {
                    split_color(orb.id)
                } else {
                    0xffcf68
                };
                if detailed {
                    self.shadow(
                        vec3(orb.x, 0.012, world_z(orb.y)),
                        vec3(0.62, 1.0, 0.62),
                        Color {
                            a: 95,
                            ..Color::BLACK
                        },
                    );
                }
                if !reflected {
                    for (index, (_, at)) in self
                        .trails
                        .iter()
                        .rev()
                        .filter(|(id, _)| *id == orb.id)
                        .take(trail_limit(quality))
                        .enumerate()
                    {
                        let fade = 1.0 - index as f32 / trail_limit(quality) as f32;
                        self.block(
                            vec3(at[0], at[1], at[2]),
                            vec3(0.11 * fade, 0.11 * fade, 0.11 * fade),
                            Color {
                                a: (fade * 180.0) as u8,
                                ..Color::hex(tint)
                            },
                        );
                    }
                }
                let emission = if flashed {
                    1.7
                } else if orb.caught {
                    1.2
                } else {
                    0.72
                };
                if detailed {
                    self.lit_detail_sphere.set_emission(emission);
                } else {
                    self.lit_sphere.set_emission(emission);
                }
                DrawModelEx(
                    if detailed {
                        self.detail_sphere
                    } else {
                        self.sphere
                    },
                    vec3(position[0], position[1], position[2]),
                    UP,
                    (frame.tick as f32 * 3.2).to_degrees(),
                    vec3(0.46, 0.46, 0.46),
                    Color::hex(tint),
                );
                if detailed {
                    self.lit_detail_sphere.set_emission(0.0);
                } else {
                    self.lit_sphere.set_emission(0.0);
                }
                if !reflected && (orb.attached || orb.caught) {
                    line3(
                        vec3(orb.x, 0.18, world_z(orb.y) - 0.55),
                        vec3(orb.x, 0.18, world_z(-8.2)),
                        Color::hex(0xffdc91),
                    );
                }
            }
        }

        fn draw_guide(&self, frame: &GameplaySnapshot, color: u32) {
            if !frame.path_guide {
                return;
            }
            let Some(orb) = frame.orbs.iter().find(|orb| orb.active && !orb.attached) else {
                return;
            };
            let mut from = [orb.x, orb.y];
            let mut velocity = [orb.vx, orb.vy];
            for _ in 0..2 {
                let x_time = if velocity[0] > 0.0 {
                    (7.72 - from[0]) / velocity[0]
                } else if velocity[0] < 0.0 {
                    (-7.72 - from[0]) / velocity[0]
                } else {
                    f32::INFINITY
                };
                let z_time = if velocity[1] < 0.0 {
                    (-8.0 - from[1]) / velocity[1]
                } else {
                    (9.4 - from[1]) / velocity[1]
                };
                let time = x_time.min(z_time).max(0.0);
                let to = [from[0] + velocity[0] * time, from[1] + velocity[1] * time];
                line3(
                    vec3(from[0], 0.76, world_z(from[1])),
                    vec3(to[0], 0.76, world_z(to[1])),
                    Color::hex(color),
                );
                if x_time <= z_time {
                    velocity[0] = -velocity[0];
                } else if velocity[1] < 0.0 {
                    line3(
                        vec3(to[0], 0.76, world_z(to[1])),
                        vec3(frame.paddle.x, 0.76, world_z(-8.2)),
                        Color::hex(0xffd18c),
                    );
                    break;
                } else {
                    velocity[1] = -velocity[1];
                }
                from = to;
            }
        }

        fn draw_particles(&self) {
            for particle in &self.particles {
                let alpha = (particle.life.clamp(0.0, 1.0) * 220.0) as u8;
                self.lit_cube.set_emission(0.5 * particle.life);
                self.block(
                    vec3(particle.at[0], particle.at[1], particle.at[2]),
                    vec3(
                        0.09 * particle.life,
                        0.09 * particle.life,
                        0.09 * particle.life,
                    ),
                    Color {
                        a: alpha,
                        ..Color::hex(particle.color)
                    },
                );
            }
            self.lit_cube.set_emission(0.0);
        }

        fn draw_hud(
            &self,
            frame: &GameplaySnapshot,
            requested: FxQuality,
            active: FxQuality,
            fallback: bool,
            reduced_motion: bool,
        ) {
            let width = screen_width();
            let height = screen_height();
            let mut score = TextBuffer::<48>::new();
            write!(
                &mut score,
                "SCORE {:06}   BEST {:06}",
                frame.record.score, frame.record.best_score
            )
            .expect("score text fits its fixed buffer");
            let mut wave = TextBuffer::<32>::new();
            write!(
                &mut wave,
                "STAGE {:02}   WAVE {}/5",
                frame.wave.stage + 1,
                frame.wave.wave
            )
            .expect("wave text fits its fixed buffer");
            let mut combo = TextBuffer::<16>::new();
            if frame.combo > 0 {
                write!(&mut combo, "COMBO x{}", frame.combo_multiplier)
                    .expect("combo text fits its fixed buffer");
            } else {
                combo
                    .write_str("COMBO --")
                    .expect("empty combo text fits its fixed buffer");
            }
            DrawRectangle(
                0,
                0,
                width,
                54,
                Color {
                    a: 210,
                    ..Color::hex(0x080d20)
                },
            );
            DrawRectangle(
                16,
                11,
                144,
                31,
                Color {
                    a: 235,
                    ..Color::hex(0x162442)
                },
            );
            DrawRectangleLines(16, 11, 144, 31, Color::hex(0x526d9c));
            text(c"PRISM BREAKER", 26, 18, 15, INK);
            text(wave.as_c_str(), 178, 12, 12, Color::hex(0xa9c4ec));
            text(score.as_c_str(), 178, 30, 12, Color::hex(0xe8efff));
            DrawRectangle(
                width - 158,
                11,
                142,
                31,
                Color {
                    a: 238,
                    ..Color::hex(0x162442)
                },
            );
            DrawRectangleLines(
                width - 158,
                11,
                142,
                31,
                Color::hex(quality_color(requested)),
            );
            let quality = quality_c_str(requested);
            let quality_width = MeasureText(quality, 12);
            DrawText(
                quality,
                width - 158 + (142 - quality_width) / 2,
                21,
                12,
                Color::hex(quality_color(requested)),
            );
            if fallback {
                text_right(
                    fallback_text(active),
                    width - 20,
                    56,
                    10,
                    Color::hex(0xffb76b),
                );
            }
            let mut lives = TextBuffer::<16>::new();
            write!(&mut lives, "LIVES {}", frame.record.lives)
                .expect("lives text fits its fixed buffer");
            text(lives.as_c_str(), 20, 68, 13, Color::hex(0xffb0a5));
            text_right(combo.as_c_str(), width - 24, 68, 13, Color::hex(0x8af5e7));
            text(
                c"ARROWS / STICK: MOVE  A: LAUNCH/CATCH  B: PRECISION  X: CAMERA  Y: GUIDE  R3: LESS MOTION",
                20,
                height - 22,
                9,
                Color::hex(0x9caecc),
            );
            if reduced_motion {
                text_right(
                    c"REDUCED MOTION",
                    width - 24,
                    height - 42,
                    9,
                    Color::hex(0x9de8d1),
                );
            }
            if frame.attract || frame.state == GameState::Title {
                centered(
                    c"PRISM COURT ONLINE",
                    height / 2 - 20,
                    22,
                    Color::hex(0xaaf7ff),
                );
                centered(
                    c"PRESS A OR START TO DEFEND THE LATTICE",
                    height / 2 + 12,
                    12,
                    INK,
                );
            } else if frame.state == GameState::Paused {
                centered(c"PAUSED", height / 2 - 12, 24, Color::hex(0xffd58a));
            } else if frame.state == GameState::GameOver {
                centered(c"LATTICE LOST", height / 2 - 20, 24, Color::hex(0xff8195));
                centered(c"PRESS A TO RESTART", height / 2 + 14, 12, INK);
            } else if frame.state == GameState::StageClear {
                centered(
                    c"WAVE STABILIZED",
                    height / 2 - 12,
                    22,
                    Color::hex(0x9df6dc),
                );
            }
            if frame.guardian.segments > 0 && frame.wave.wave == 5 {
                let mut label = TextBuffer::<20>::new();
                write!(&mut label, "GUARDIAN  {}", frame.guardian.segments)
                    .expect("guardian text fits its fixed buffer");
                centered(label.as_c_str(), 74, 12, Color::hex(0xffbd73));
            }
        }

        fn event_effect(
            &mut self,
            event: &GameEvent,
            quality: FxQuality,
            frame: &GameplaySnapshot,
            reduced_motion: bool,
        ) {
            match event.kind {
                GameEventKind::BrickHit
                | GameEventKind::PrismHit
                | GameEventKind::OrbSplit
                | GameEventKind::GuardianBreak
                | GameEventKind::LifeLost => {
                    let color = match event.kind {
                        GameEventKind::PrismHit | GameEventKind::OrbSplit => 0x70fff0,
                        GameEventKind::GuardianBreak => 0xffbe66,
                        GameEventKind::LifeLost => 0xff6587,
                        _ => 0x82b9ff,
                    };
                    let amount = particle_burst(quality, event.kind == GameEventKind::PrismHit);
                    let limit = particle_limit(quality);
                    for index in 0..amount {
                        let angle = self.random() * std::f32::consts::TAU;
                        let speed = 0.018 + self.random() * 0.05;
                        let y = 0.38 + self.random() * 0.52;
                        let upward = 0.018 + self.random() * 0.03;
                        let life = 0.6 + self.random() * 0.4;
                        if self.particles.len() >= limit {
                            self.particles.remove(0);
                        }
                        self.particles.push(Particle {
                            at: [event.position[0], y, world_z(event.position[1])],
                            velocity: [angle.cos() * speed, upward, angle.sin() * speed],
                            life,
                            color: if index % 3 == 0 { 0xffd977 } else { color },
                        });
                    }
                    if !reduced_motion
                        && event.kind != GameEventKind::OrbSplit
                        && event.kind != GameEventKind::LifeLost
                        && !frame
                            .bricks
                            .iter()
                            .any(|brick| brick.id as u32 == event.entity_id)
                    {
                        let duration = if event.kind == GameEventKind::BrickHit {
                            8
                        } else {
                            14
                        };
                        self.start_shake(0.16, duration);
                    }
                    if event.kind == GameEventKind::LifeLost && !reduced_motion {
                        self.start_shake(0.17, 20);
                    }
                }
                GameEventKind::PaddleHit => {
                    self.flash_orb = event.entity_id;
                    self.flash_frames = 1;
                }
                _ => {}
            }
        }

        fn start_shake(&mut self, strength: f32, duration: u8) {
            if duration >= self.shake_remaining {
                self.shake_strength = strength.min(0.179);
                self.shake_duration = duration;
                self.shake_remaining = duration;
            }
        }

        fn move_particles(&mut self) {
            for particle in &mut self.particles {
                particle.at[0] += particle.velocity[0];
                particle.at[1] += particle.velocity[1];
                particle.at[2] += particle.velocity[2];
                particle.velocity[1] -= 0.0015;
                particle.life -= 0.025;
            }
            self.particles.retain(|particle| particle.life > 0.0);
        }

        fn update_trails(&mut self, frame: &GameplaySnapshot, quality: FxQuality) {
            for orb in frame.orbs.iter().filter(|orb| orb.active && !orb.attached) {
                self.trails
                    .push_back((orb.id, [orb.x, 0.54, world_z(orb.y)]));
            }
            while self.trails.len() > trail_capacity(quality) {
                self.trails.pop_front();
            }
        }

        fn glow(&self, bloom: &Bloom) {
            let (width, height) = (bloom.a.texture.width, bloom.a.texture.height);
            SetShaderValue(
                self.bright,
                self.bright_texel,
                &[
                    1.0 / self.target_size.0 as f32,
                    1.0 / self.target_size.1 as f32,
                ],
            );
            pass(bloom.a, self.bright, self.picture.texture);
            SetShaderValue(self.blur, self.blur_direction, &[1.0 / width as f32, 0.0]);
            pass(bloom.b, self.blur, bloom.a.texture);
            SetShaderValue(self.blur, self.blur_direction, &[0.0, 1.0 / height as f32]);
            pass(bloom.a, self.blur, bloom.b.texture);
        }

        fn block(&self, position: Vector3, size: Vector3, color: Color) {
            DrawModelEx(self.cube, position, UP, 0.0, size, color);
        }

        fn shadow(&self, position: Vector3, size: Vector3, color: Color) {
            rlDisableDepthMask();
            DrawModelEx(self.shadow, position, UP, 0.0, size, color);
            rlEnableDepthMask();
        }

        fn lit_programs(&self) -> [&LitProgram; 5] {
            [
                &self.lit_cube,
                &self.lit_sphere,
                &self.lit_crystal,
                &self.lit_detail_sphere,
                &self.lit_detail_crystal,
            ]
        }

        fn limit_particles(&mut self, limit: usize) {
            if self.particles.len() > limit {
                self.particles.drain(0..self.particles.len() - limit);
            }
        }

        fn random(&mut self) -> f32 {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            (self.seed >> 8) as f32 / (1 << 24) as f32
        }
    }

    impl Drop for Scene {
        fn drop(&mut self) {
            // The game is dropped before the runtime closes the current graphics context.
            // Each model owns a distinct lit shader, released by its material during unload.
            UnloadModel(self.cube);
            UnloadModel(self.sphere);
            UnloadModel(self.crystal);
            UnloadModel(self.detail_sphere);
            UnloadModel(self.detail_crystal);
            UnloadModel(self.shadow);
            UnloadRenderTexture(self.picture);
            self.quarter.unload();
            self.half.unload();
            unsafe {
                unload_shader(self.bright);
                unload_shader(self.blur);
                unload_shader(self.grade);
                if !self.shadow_valid {
                    unload_shader(self.shadow_program);
                }
                for program in self.lit_programs() {
                    if !program.valid {
                        unload_shader(program.shader);
                    }
                }
            }
        }
    }

    fn target(width: i32, height: i32) -> RenderTexture {
        let result = LoadRenderTexture(width.max(1), height.max(1));
        if result.id != 0 && result.texture.id != 0 {
            SetTextureFilter(result.texture, TEXTURE_FILTER_BILINEAR);
        }
        result
    }

    fn screen_size() -> (i32, i32) {
        (screen_width().max(1), screen_height().max(1))
    }

    fn pass(destination: RenderTexture, shader: Shader, source: Texture) {
        BeginTextureMode(destination);
        BeginShaderMode(shader);
        blit(
            source,
            destination.texture.width,
            destination.texture.height,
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

    fn set_vec3(shader: Shader, location: i32, value: [f32; 3]) {
        SetShaderValue(shader, location, &value);
    }

    fn line3(from: Vector3, to: Vector3, color: Color) {
        DrawLine3D(from, to, color);
    }

    fn stage_palette(frame: &GameplaySnapshot) -> (u32, u32, u32) {
        let stage = frame.wave.stage % 4;
        let (sky, crystal) = match stage {
            0 => (0x091329, 0x55c5ff),
            1 => (0x17102b, 0xb47cff),
            2 => (0x101d2d, 0x63efd1),
            _ => (0x241326, 0xff8b71),
        };
        let crystal = if frame.prism_palette_ticks > 0 {
            if frame.prism_palette_ticks % 30 < 15 {
                0x5effd6
            } else {
                0xff70bc
            }
        } else {
            crystal
        };
        (sky, crystal, 0xffbc68)
    }

    fn pulse(tick: u64, amount: f32) -> f32 {
        (tick as f32 * 0.08).sin().abs() * amount
    }

    fn color_linear(color: u32) -> [f32; 3] {
        [16, 8, 0].map(|shift| (((color >> shift) & 255) as f32 / 255.0).powf(2.2))
    }

    fn split_color(id: u32) -> u32 {
        match id % 3 {
            0 => 0x81edff,
            1 => 0xff89cf,
            _ => 0xb4ff8a,
        }
    }

    fn world_z(play_y: f32) -> f32 {
        -play_y
    }

    fn quality_color(quality: FxQuality) -> u32 {
        match quality {
            FxQuality::Low => 0x96caff,
            FxQuality::Medium => 0x9de8d1,
            FxQuality::High => 0xe0b4ff,
            FxQuality::Ultra => 0xffd47c,
        }
    }

    fn particle_limit(quality: FxQuality) -> usize {
        match quality {
            FxQuality::Low => 16,
            FxQuality::Medium => 32,
            FxQuality::High => 48,
            FxQuality::Ultra => PARTICLE_LIMIT,
        }
    }

    fn particle_burst(quality: FxQuality, prism: bool) -> usize {
        match (quality, prism) {
            (FxQuality::Low, false) => 4,
            (FxQuality::Low, true) => 8,
            (FxQuality::Medium, false) => 6,
            (FxQuality::Medium, true) => 12,
            (FxQuality::High, false) => 9,
            (FxQuality::High, true) => 16,
            (FxQuality::Ultra, false) => 12,
            (FxQuality::Ultra, true) => 20,
        }
    }

    fn trail_capacity(quality: FxQuality) -> usize {
        match quality {
            FxQuality::Low => 12,
            FxQuality::Medium => 20,
            FxQuality::High => 28,
            FxQuality::Ultra => 36,
        }
    }

    fn trail_limit(quality: FxQuality) -> usize {
        match quality {
            FxQuality::Low => 6,
            FxQuality::Medium => 8,
            FxQuality::High => 10,
            FxQuality::Ultra => 12,
        }
    }

    fn quality_c_str(quality: FxQuality) -> &'static CStr {
        match quality {
            FxQuality::Low => c"FX LOW",
            FxQuality::Medium => c"FX MEDIUM",
            FxQuality::High => c"FX HIGH",
            FxQuality::Ultra => c"FX ULTRA",
        }
    }

    fn fallback_text(quality: FxQuality) -> &'static CStr {
        match quality {
            FxQuality::Low => c"FX FALLBACK: LOW",
            FxQuality::Medium => c"FX FALLBACK: MEDIUM",
            FxQuality::High => c"FX FALLBACK: HIGH",
            FxQuality::Ultra => c"FX FALLBACK: ULTRA",
        }
    }

    fn text(value: &CStr, x: i32, y: i32, size: i32, color: Color) {
        DrawText(value, x + 1, y + 1, size, Color::BLACK);
        DrawText(value, x, y, size, color);
    }

    fn text_right(value: &CStr, right: i32, y: i32, size: i32, color: Color) {
        let width = MeasureText(value, size);
        DrawText(value, right - width + 1, y + 1, size, Color::BLACK);
        DrawText(value, right - width, y, size, color);
    }

    fn centered(value: &CStr, y: i32, size: i32, color: Color) {
        let width = MeasureText(value, size);
        DrawRectangle(
            (screen_width() - width - 34) / 2,
            y - 8,
            width + 34,
            size + 18,
            Color {
                a: 220,
                ..Color::hex(0x0b1226)
            },
        );
        DrawText(
            value,
            (screen_width() - width) / 2 + 1,
            y + 1,
            size,
            Color::BLACK,
        );
        DrawText(value, (screen_width() - width) / 2, y, size, color);
    }

    const LIT_VERTEX: &std::ffi::CStr = c"#version 100
precision mediump float;
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 eye;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying float viewDepth;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    worldPosition = world.xyz;
    worldNormal = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    viewDepth = length(eye - world.xyz);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

    const LIT_FRAGMENT: &std::ffi::CStr = c"#version 100
precision mediump float;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying float viewDepth;
uniform vec4 colDiffuse;
uniform vec3 eye;
uniform vec3 sunDirection;
uniform vec3 orbPosition;
uniform vec3 orbColor;
uniform vec3 fogColor;
uniform vec2 fogRange;
uniform float emission;
uniform float metallic;
uniform float gridStrength;
uniform float opacity;
void main() {
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(eye - worldPosition);
    vec3 albedo = pow(colDiffuse.rgb, vec3(2.2));
    float diffuse = max(dot(n, normalize(sunDirection)), 0.0);
    vec3 key = albedo * (0.25 + 1.25 * diffuse);
    vec3 toOrb = orbPosition - worldPosition;
    float d2 = dot(toOrb, toOrb);
    float point = max(dot(n, normalize(toOrb)), 0.0) / (1.0 + d2 * 0.16);
    vec3 color = key + orbColor * point * 1.15 + albedo * emission;
    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    float specular = pow(max(dot(reflect(-normalize(sunDirection), n), v), 0.0), 24.0);
    color += mix(vec3(0.05), albedo, metallic) * rim * (0.32 + metallic * 0.7);
    color += vec3(1.0, 0.83, 0.58) * specular * (0.12 + metallic * 0.8);
    vec2 gridCell = abs(fract(worldPosition.xz) - 0.5);
    float gridLine = (1.0 - smoothstep(0.47, 0.5, max(gridCell.x, gridCell.y)))
        * step(worldPosition.y, 0.12) * smoothstep(0.75, 0.99, n.y);
    color += vec3(0.11, 0.2, 0.34) * gridLine * gridStrength;
    float fog = smoothstep(fogRange.x, fogRange.y, viewDepth);
    color = mix(color, fogColor, fog);
    gl_FragColor = vec4(pow(max(color, vec3(0.0)), vec3(1.0 / 2.2)), colDiffuse.a * opacity);
}";

    const BRIGHT: &std::ffi::CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
vec3 bright(vec2 at) {
    vec3 color = texture2D(texture0, at).rgb;
    return color * smoothstep(0.68, 0.98, dot(color, vec3(0.2126, 0.7152, 0.0722)));
}
void main() {
    vec3 sum = bright(fragTexCoord - texel) + bright(fragTexCoord + texel)
        + bright(fragTexCoord + vec2(texel.x, -texel.y))
        + bright(fragTexCoord + vec2(-texel.x, texel.y));
    gl_FragColor = vec4(sum * 0.25, 1.0);
}";

    const BLUR: &std::ffi::CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 direction;
void main() {
    vec3 sum = texture2D(texture0, fragTexCoord).rgb * 0.227;
    sum += (texture2D(texture0, fragTexCoord + direction * 1.3846).rgb
        + texture2D(texture0, fragTexCoord - direction * 1.3846).rgb) * 0.3162;
    sum += (texture2D(texture0, fragTexCoord + direction * 3.2308).rgb
        + texture2D(texture0, fragTexCoord - direction * 3.2308).rgb) * 0.0703;
    gl_FragColor = vec4(sum, 1.0);
}";

    const GRADE: &std::ffi::CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.38);
    vec2 centered = fragTexCoord - 0.5;
    float vignette = 1.0 - dot(centered, centered) * 0.86;
    gl_FragColor = vec4(color * vignette, 1.0);
}";

    const SHADOW_VERTEX: &std::ffi::CStr = c"#version 100
precision mediump float;
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
uniform mat4 mvp;
varying vec2 uv;
void main() {
    uv = vertexTexCoord;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

    const SHADOW_FRAGMENT: &std::ffi::CStr = c"#version 100
precision mediump float;
varying vec2 uv;
uniform vec4 colDiffuse;
void main() {
    vec2 p = abs(uv - 0.5) * 2.0;
    float radius = length(p);
    float soft = exp(-radius * radius * 3.6) * (1.0 - smoothstep(0.72, 1.0, radius));
    gl_FragColor = vec4(0.008, 0.012, 0.025, soft * colDiffuse.a);
}";
}

#[cfg(target_arch = "wasm32")]
use platform::Scene;
