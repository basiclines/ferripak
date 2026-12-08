use crate::gameplay::{
    GameSnapshot, Gravity,
    entities::{Board, CELL_COUNT, GameMode},
    rules::shard_cells,
};
use crate::visuals::{
    FxQuality,
    effects::VisualEffects,
    meshes::{CELL_SIZE, FLOOR_Y, Meshes, cell_center},
    shaders,
};
use raylib::*;

use super::palette::{Palette, palette, rgb_linear};

const WELL_EDGE: f32 = 4.12;

pub struct World {
    meshes: Meshes,
    program: LitProgram,
}

struct LitProgram {
    shader: Shader,
    eye: i32,
    sun: i32,
    sky: i32,
    emission: i32,
    metallic: i32,
    fresnel: i32,
    floor: i32,
}

impl LitProgram {
    fn new() -> Self {
        let shader = LoadShaderFromMemory(Some(shaders::LIT_VERTEX), shaders::LIT_FRAGMENT);
        Self {
            shader,
            eye: GetShaderLocation(shader, c"eye"),
            sun: GetShaderLocation(shader, c"sunDirection"),
            sky: GetShaderLocation(shader, c"skyColor"),
            emission: GetShaderLocation(shader, c"emission"),
            metallic: GetShaderLocation(shader, c"metallic"),
            fresnel: GetShaderLocation(shader, c"fresnelBoost"),
            floor: GetShaderLocation(shader, c"floorSurface"),
        }
    }

    fn ready(&self) -> bool {
        [
            self.eye,
            self.sun,
            self.sky,
            self.emission,
            self.metallic,
            self.fresnel,
            self.floor,
        ]
        .into_iter()
        .all(|location| location >= 0)
    }

    fn set_frame(&self, camera: Camera3D, palette: Palette, gravity: Gravity) {
        let sun = match gravity {
            Gravity::PositiveX => [0.7, 0.8, 0.35],
            Gravity::PositiveZ => [-0.35, 0.8, 0.7],
            Gravity::NegativeX => [-0.7, 0.8, -0.35],
            Gravity::NegativeZ => [0.35, 0.8, -0.7],
        };
        set_vec3(
            self.shader,
            self.eye,
            [camera.position.x, camera.position.y, camera.position.z],
        );
        set_vec3(self.shader, self.sun, sun);
        set_vec3(self.shader, self.sky, rgb_linear(palette.sky));
        set_vec3(self.shader, self.emission, [0.0; 3]);
        self.surface(0.25, 0.0, [0.0; 3], 0.0);
    }

    fn surface(&self, metallic: f32, fresnel: f32, emission: [f32; 3], reflection: f32) {
        set_float(self.shader, self.metallic, metallic);
        set_float(self.shader, self.fresnel, fresnel);
        set_vec3(self.shader, self.emission, emission);
        set_float(self.shader, self.floor, reflection);
    }
}

impl Drop for LitProgram {
    fn drop(&mut self) {
        unsafe {
            raylib_unload_shader(self.shader);
        }
    }
}

impl World {
    pub fn new() -> Self {
        let program = LitProgram::new();
        let meshes = Meshes::new(program.shader, program.ready());
        Self { meshes, program }
    }

    pub fn shader_ready(&self) -> bool {
        self.program.ready()
    }

    pub fn draw_reflection(
        &self,
        snapshot: &GameSnapshot,
        camera: Camera3D,
        quality: FxQuality,
        reduced_motion: bool,
    ) {
        BeginMode3D(camera);
        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlTranslatef(0.0, FLOOR_Y * 2.0, 0.0);
        rlScalef(1.0, -1.0, 1.0);
        self.program
            .set_frame(camera, palette(snapshot.stage), snapshot.gravity);
        self.draw_arena(snapshot, quality, reduced_motion);
        rlPopMatrix();
        rlEnableBackfaceCulling();
        EndMode3D();
    }

    pub fn draw(
        &mut self,
        snapshot: &GameSnapshot,
        camera: Camera3D,
        quality: FxQuality,
        reflection: Option<Texture>,
        reduced_motion: bool,
        effects: &VisualEffects,
    ) {
        let colors = palette(snapshot.stage);
        ClearBackground(Color::hex(colors.sky));
        BeginMode3D(camera);
        self.program.set_frame(camera, colors, snapshot.gravity);
        let profile = quality.profile();
        let floor_metallic = if profile.reflection_strength > 0.0 {
            0.82
        } else {
            0.18
        };
        self.program
            .surface(floor_metallic, 0.06, [0.0; 3], profile.reflection_strength);
        self.meshes.draw_floor(
            Color {
                a: profile.floor_alpha,
                ..Color::hex(colors.floor)
            },
            reflection,
        );
        self.program.surface(
            if profile.detailed_geometry {
                0.76
            } else {
                0.34
            },
            if profile.detailed_geometry {
                0.54
            } else {
                0.08
            },
            [0.0; 3],
            0.0,
        );
        self.draw_backdrop(snapshot.frame, quality, colors, reduced_motion);
        self.draw_arena(snapshot, quality, reduced_motion);
        self.draw_particles(effects, quality, colors);
        EndMode3D();
    }

    fn draw_particles(&self, effects: &VisualEffects, quality: FxQuality, colors: Palette) {
        self.program
            .surface(0.08, 0.18, rgb_linear(colors.light), 0.0);
        for particle in effects.particles().take(quality.particle_budget()) {
            let fade = particle.life as f32 / particle.lifetime.max(1) as f32;
            self.meshes.draw_sphere(
                particle.position,
                0.035 + fade * 0.045,
                Color {
                    a: (fade * 220.0) as u8,
                    ..Color::hex(colors.accent)
                },
            );
        }
    }

    fn draw_backdrop(&self, frame: u64, quality: FxQuality, colors: Palette, reduced_motion: bool) {
        let detail = quality.uses_showcase_meshes();
        self.program
            .surface(0.68, 0.55, rgb_linear(colors.light), 0.0);
        for (index, (x, z, height)) in [
            (-8.2, -7.0, 8.0),
            (-7.4, 7.5, 6.0),
            (8.0, -7.4, 7.0),
            (7.4, 7.5, 9.0),
        ]
        .into_iter()
        .enumerate()
        {
            let quality_boost = if detail { 1.0 } else { 0.5 };
            let wobble = if detail && !reduced_motion {
                ((frame as f32 * 0.015) + index as f32).sin() * 0.12
            } else {
                0.0
            };
            self.meshes.draw_backdrop_spire(
                [x, 0.0, z],
                height * quality_boost + 2.0,
                Color::hex(colors.rail),
            );
            self.meshes.draw_sphere(
                [x, height * quality_boost + 2.25 + wobble, z],
                0.16,
                Color::hex(colors.accent),
            );
        }
    }

    fn draw_arena(&self, snapshot: &GameSnapshot, quality: FxQuality, reduced_motion: bool) {
        let colors = palette(snapshot.stage);
        self.draw_rails(snapshot.frame, colors, reduced_motion);
        if quality.profile().detailed_geometry {
            self.draw_contact_shadows(snapshot);
        }
        self.draw_occupied(snapshot, quality, colors);
        self.draw_ghost(snapshot, colors);
        self.draw_active(snapshot, quality, colors, reduced_motion);
        if snapshot.mode == GameMode::StageClear && !reduced_motion {
            self.draw_clear_sparkles(snapshot.frame, colors);
        }
    }

    fn draw_rails(&self, frame: u64, colors: Palette, reduced_motion: bool) {
        self.program.surface(0.52, 0.18, [0.0; 3], 0.0);
        let rail = Color::hex(colors.rail);
        for side in [-1.0, 1.0] {
            self.meshes
                .draw_cube([side * WELL_EDGE, 7.9, 0.0], [0.18, 16.2, 0.22], rail);
            self.meshes
                .draw_cube([0.0, 7.9, side * WELL_EDGE], [8.4, 16.2, 0.18], rail);
        }
        self.meshes.draw_cube(
            [0.0, 16.18, 0.0],
            [8.45, 0.12, 8.45],
            Color { a: 220, ..rail },
        );
        self.draw_rail_lights(frame, colors, reduced_motion);
    }

    fn draw_contact_shadows(&self, snapshot: &GameSnapshot) {
        self.program.surface(0.0, 0.0, [0.0; 3], 0.0);
        rlDisableDepthMask();
        for index in 0..CELL_COUNT {
            if snapshot.occupied[index / 64] & (1u64 << (index % 64)) == 0 {
                continue;
            }
            let cell = Board::cell_at(index).expect("board index is in range");
            if cell.y == 0 {
                let [x, _, z] = cell_center(cell);
                self.meshes.draw_shadow([x, FLOOR_Y + 0.025, z], 0.43);
            }
        }
        if let Some(active) = snapshot.active {
            for cell in shard_cells(active, snapshot.gravity) {
                let [x, _, z] = cell_center(cell);
                self.meshes.draw_shadow([x, FLOOR_Y + 0.025, z], 0.46);
            }
        }
        rlEnableDepthMask();
    }

    fn draw_occupied(&self, snapshot: &GameSnapshot, quality: FxQuality, colors: Palette) {
        let ultra = quality.uses_showcase_meshes();
        self.program.surface(
            if ultra { 0.48 } else { 0.14 },
            if ultra { 0.38 } else { 0.0 },
            [0.0; 3],
            0.0,
        );
        for index in 0..CELL_COUNT {
            if snapshot.occupied[index / 64] & (1u64 << (index % 64)) == 0 {
                continue;
            }
            let cell = Board::cell_at(index).expect("board index is in range");
            let tint = if (cell.x as i16 + cell.y as i16 + cell.z as i16) % 3 == 0 {
                Color::hex(colors.block)
            } else {
                Color::hex(colors.rail)
            };
            self.meshes
                .draw_cell(cell, tint, ultra, Color::hex(colors.accent));
        }
    }

    fn draw_ghost(&self, snapshot: &GameSnapshot, colors: Palette) {
        let Some(ghost) = snapshot.ghost else {
            return;
        };
        self.program.surface(0.05, 0.0, [0.06, 0.22, 0.24], 0.0);
        for cell in shard_cells(ghost, snapshot.gravity) {
            let [x, y, z] = cell_center(cell);
            self.meshes.draw_cube(
                [x, y, z],
                [CELL_SIZE * 0.9; 3],
                Color {
                    a: 80,
                    ..Color::hex(colors.accent)
                },
            );
        }
    }

    fn draw_active(
        &self,
        snapshot: &GameSnapshot,
        quality: FxQuality,
        colors: Palette,
        reduced_motion: bool,
    ) {
        let Some(active) = snapshot.active else {
            return;
        };
        let ultra = quality.uses_showcase_meshes();
        self.program.surface(
            if ultra { 0.72 } else { 0.25 },
            if ultra { 0.62 } else { 0.18 },
            rgb_linear(colors.light).map(|value| {
                if reduced_motion {
                    value * 0.88
                } else {
                    value * (0.78 + (snapshot.frame as f32 * 0.09).sin().abs() * 0.22)
                }
            }),
            0.0,
        );
        for cell in shard_cells(active, snapshot.gravity) {
            self.meshes.draw_cell(
                cell,
                Color::hex(colors.accent),
                ultra,
                Color::hex(colors.light),
            );
        }
    }

    fn draw_rail_lights(&self, frame: u64, colors: Palette, reduced_motion: bool) {
        self.program
            .surface(0.12, 0.22, rgb_linear(colors.accent), 0.0);
        for index in 0..8 {
            let t = index as f32 / 7.0;
            let pulse = if reduced_motion {
                0.72
            } else if index == ((frame / 8) % 8) as usize {
                1.0
            } else {
                0.5
            };
            self.meshes.draw_sphere(
                [-WELL_EDGE + 0.12, 0.6 + t * 14.8, 0.0],
                0.07 * pulse,
                Color::hex(colors.accent),
            );
        }
    }

    fn draw_clear_sparkles(&self, frame: u64, colors: Palette) {
        self.program
            .surface(0.05, 0.45, rgb_linear(colors.light), 0.0);
        for index in 0..12 {
            let angle = frame as f32 * 0.08 + index as f32 * 0.524;
            let radius = 3.2 + (frame as f32 * 0.04 + index as f32).sin() * 0.3;
            self.meshes.draw_sphere(
                [
                    angle.cos() * radius,
                    6.0 + (index % 4) as f32 * 2.0,
                    angle.sin() * radius,
                ],
                0.08,
                Color::hex(colors.accent),
            );
        }
    }
}

fn set_float(shader: Shader, location: i32, value: f32) {
    if location >= 0 {
        SetShaderValue(shader, location, &value);
    }
}

fn set_vec3(shader: Shader, location: i32, value: [f32; 3]) {
    if location >= 0 {
        SetShaderValue(shader, location, &value);
    }
}

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn raylib_unload_shader(shader: Shader);
}
