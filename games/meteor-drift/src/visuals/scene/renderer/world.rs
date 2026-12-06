use raylib::*;

use super::geometry::draw_ring;
use super::{
    BEACONS, FLOOR_COLOR, NONE, Renderer, SKY, SUN, Tier, UP, color_linear, set_emission, set_vec3,
    world,
};
use crate::gameplay::GameSnapshot;
use crate::visuals::postfx;

const REFLECTION_ALPHA: u8 = 56;

impl Renderer {
    pub(super) fn draw_world(&self, snapshot: &GameSnapshot, tier: Tier, camera: Camera3D) {
        let wave = snapshot.wave as usize % SKY.len();
        ClearBackground(Color::hex(SKY[wave]));
        self.set_lighting(snapshot, camera, tier);
        BeginMode3D(camera);
        self.draw_environment(snapshot, tier, camera);
        if matches!(tier, Tier::High | Tier::Ultra) {
            rlDisableBackfaceCulling();
            rlPushMatrix();
            rlScalef(1.0, -1.0, 1.0);
            self.draw_objects(snapshot, tier);
            BeginBlendMode(BLEND_ALPHA);
            self.draw_arena_rings(snapshot, tier, 1.0);
            EndBlendMode();
            rlPopMatrix();
            rlEnableBackfaceCulling();
        }
        self.draw_floor(tier);
        self.draw_grid();
        self.draw_objects(snapshot, tier);
        EndMode3D();
    }

    fn set_lighting(&self, snapshot: &GameSnapshot, camera: Camera3D, tier: Tier) {
        set_vec3(
            self.lit.shader,
            self.lit.eye,
            [camera.position.x, camera.position.y, camera.position.z],
        );
        set_vec3(self.lit.shader, self.lit.sun, SUN);
        set_vec3(
            self.lit.shader,
            self.lit.fog,
            color_linear(SKY[snapshot.wave as usize % SKY.len()]),
        );
        SetShaderValue(
            self.lit.shader,
            self.lit.fog_density,
            &if tier == Tier::Low { 0.006f32 } else { 0.012 },
        );
        SetShaderValue(
            self.lit.shader,
            self.lit.metallic,
            &if tier == Tier::Ultra { 0.78f32 } else { 0.18 },
        );
        SetShaderValue(self.lit.shader, self.lit.shadow_strength, &0.0f32);
        let colors = [
            [0.08, 0.85, 0.88],
            [1.0, 0.34, 0.12],
            [0.2, 0.42, 1.0],
            [1.0, 0.74, 0.28],
        ];
        let dynamic_lights = usize::from(postfx::plan(tier.quality()).dynamic_lights).min(4);
        let mut nearest = [None; 4];
        for core in &snapshot.cores {
            let dx = world(core.x) - world(snapshot.skiff.x);
            let dz = world(core.y) - world(snapshot.skiff.y);
            let distance = dx * dx + dz * dz;
            for slot in 0..dynamic_lights {
                if nearest[slot].is_none_or(|(_, best)| distance < best) {
                    for index in (slot + 1..dynamic_lights).rev() {
                        nearest[index] = nearest[index - 1];
                    }
                    nearest[slot] = Some((core, distance));
                    break;
                }
            }
        }
        for index in 0..4 {
            let enabled = index < dynamic_lights;
            let core = nearest[index].map(|(core, _)| core);
            let position = if !enabled {
                NONE
            } else {
                core.map_or([BEACONS[index].0, 1.2, BEACONS[index].1], |core| {
                    [world(core.x), 0.7, world(core.y)]
                })
            };
            set_vec3(self.lit.shader, self.lit.positions[index], position);
            set_vec3(
                self.lit.shader,
                self.lit.colors[index],
                if enabled { colors[index] } else { [0.0; 3] },
            );
        }
    }

    fn draw_environment(&self, snapshot: &GameSnapshot, tier: Tier, camera: Camera3D) {
        for (index, (x, z)) in BEACONS.into_iter().enumerate() {
            let accent = Color::hex([0x42d8d0, 0xff7959, 0x628aff, 0xffd06a][index]);
            DrawModelEx(
                self.meshes.cube,
                vec3(x, 0.8, z),
                UP,
                0.0,
                vec3(0.42, 1.6, 0.42),
                Color::hex(0x1b3440),
            );
            DrawModelEx(
                self.meshes.cube,
                vec3(x, 1.62, z),
                UP,
                0.0,
                vec3(0.18, 0.14, 0.18),
                accent,
            );
            DrawLine3D(
                vec3(x, 1.7, z),
                vec3(0.0, 0.0, 0.0),
                Color { a: 24, ..accent },
            );
        }
        let star_count = match tier {
            Tier::Low => 24,
            Tier::Medium => 48,
            Tier::High => 72,
            Tier::Ultra => 96,
        };
        for index in 0..star_count {
            let angle = index as f32 / star_count as f32 * std::f32::consts::TAU;
            let pulse =
                0.65 + 0.35 * ((self.presentation.frame as f32 * 0.025 + index as f32).sin());
            let color = Color {
                a: (pulse * 175.0) as u8,
                ..Color::hex(0x78b5c3)
            };
            let radius = 28.0 + (index % 4) as f32 * 1.8;
            let point = vec3(
                angle.cos() * radius,
                4.0 + (index % 7) as f32 * 0.8,
                angle.sin() * radius,
            );
            let size = if tier == Tier::Ultra { 0.09 } else { 0.045 };
            if matches!(tier, Tier::Low | Tier::Medium) {
                DrawCube(point, size, size, size, color);
            } else {
                DrawSphere(point, size, color);
            }
        }
        if matches!(tier, Tier::Medium | Tier::High | Tier::Ultra) {
            self.draw_nebula(camera, tier);
        }
        self.draw_arena_rings(snapshot, tier, 1.0);
        if tier == Tier::Ultra {
            for side in [-1.0f32, 1.0] {
                DrawModelEx(
                    self.meshes.cone,
                    vec3(side * 22.0, 3.2, 0.0),
                    UP,
                    0.0,
                    vec3(0.7, 6.4, 0.7),
                    Color::hex(0x233d49),
                );
            }
        }
    }

    fn draw_nebula(&self, camera: Camera3D, tier: Tier) {
        let count = match tier {
            Tier::Medium => 40,
            Tier::High => 64,
            Tier::Ultra => 96,
            Tier::Low => 0,
        };
        BeginBlendMode(BLEND_ALPHA);
        for index in 0..count {
            let seed = (index as u32)
                .wrapping_mul(0x9e37_79b9)
                .wrapping_add(0x68bc_21eb);
            let x = (seed % 5_601) as f32 / 100.0 - 28.0;
            let z = ((seed.rotate_left(13) % 5_601) as f32 / 100.0) - 28.0;
            let y = 2.0 + (seed.rotate_left(7) % 1_200) as f32 / 100.0;
            let dx = x - camera.position.x;
            let dy = y - camera.position.y;
            let dz = z - camera.position.z;
            let depth = (dx * dx + dy * dy + dz * dz).sqrt();
            let fade = (1.0 - depth / 76.0).clamp(0.0, 1.0);
            let size = 0.08 + (seed % 5) as f32 * 0.025;
            let tint = if index % 3 == 0 { 0x9b82e8 } else { 0x54aeb7 };
            DrawCube(
                vec3(x, y, z),
                size,
                size * 0.45,
                size,
                Color {
                    a: (fade * 105.0) as u8,
                    ..Color::hex(tint)
                },
            );
        }
        EndBlendMode();
    }

    fn draw_arena_rings(&self, snapshot: &GameSnapshot, tier: Tier, opacity: f32) {
        let arena = world(snapshot.arena_radius).clamp(12.0, 18.0);
        let segments = match tier {
            Tier::Low => 48,
            Tier::Medium => 72,
            Tier::High => 120,
            Tier::Ultra => 160,
        };
        let ring_color = if snapshot.arena_radius < 14 * 65_536 {
            0xff5d58
        } else {
            0x45dcd4
        };
        let alpha = |base: u8| (base as f32 * opacity).round() as u8;
        draw_ring(
            arena,
            0.045,
            segments,
            Color {
                a: alpha(255),
                ..Color::hex(ring_color)
            },
        );
        draw_ring(
            arena + 0.18,
            0.012,
            segments,
            Color {
                a: alpha(70),
                ..Color::hex(ring_color)
            },
        );
    }

    fn draw_floor(&self, tier: Tier) {
        let alpha = if matches!(tier, Tier::High | Tier::Ultra) {
            // The floor composites over the reflection, so its transparency sets the final alpha.
            255 - REFLECTION_ALPHA
        } else {
            255
        };
        let color = Color {
            a: alpha,
            ..Color::hex(FLOOR_COLOR)
        };
        if alpha < 255 {
            BeginBlendMode(BLEND_ALPHA);
        }
        set_emission(self.lit.shader, self.lit.emission, [0.004, 0.014, 0.02]);
        let shadow_strength = if tier == Tier::Ultra && self.shadows.is_some() {
            1.0f32
        } else {
            0.0
        };
        SetShaderValue(self.lit.shader, self.lit.shadow_strength, &shadow_strength);
        DrawModelEx(
            self.meshes.floor,
            vec3(0.0, -0.09, 0.0),
            UP,
            0.0,
            vec3(52.0, 0.18, 52.0),
            color,
        );
        SetShaderValue(self.lit.shader, self.lit.shadow_strength, &0.0f32);
        set_emission(self.lit.shader, self.lit.emission, [0.0; 3]);
        if alpha < 255 {
            EndBlendMode();
        }
    }

    fn draw_grid(&self) {
        let color = Color {
            a: 72,
            ..Color::hex(0x24414d)
        };
        for line in -6..=6 {
            let offset = line as f32 * 4.0;
            DrawLine3D(vec3(offset, 0.012, -24.0), vec3(offset, 0.012, 24.0), color);
            DrawLine3D(vec3(-24.0, 0.012, offset), vec3(24.0, 0.012, offset), color);
        }
    }
}
