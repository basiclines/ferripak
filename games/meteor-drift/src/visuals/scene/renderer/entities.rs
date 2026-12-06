use std::f32::consts::TAU;

use raylib::*;

use crate::gameplay::{
    GameEvent, GameSnapshot, Meteor, entities::MeteorSize as GameplayMeteorSize,
};
use crate::visuals::meshes;

use super::geometry::{draw_ring_at, draw_vertical_ring};
use super::{Renderer, Tier, UP, set_emission, world};

impl Renderer {
    pub(super) fn draw_objects(&self, snapshot: &GameSnapshot, tier: Tier) {
        let arena = world(snapshot.arena_radius).clamp(12.0, 18.0);
        if tier == Tier::Ultra {
            self.draw_contact_shadow(snapshot);
        }
        self.draw_skiff(snapshot, tier);
        for meteor in &snapshot.meteors {
            self.draw_meteor(meteor, tier);
        }
        for shot in &snapshot.shots {
            let tint = if shot.bent { 0xffa65e } else { 0x76f2e7 };
            let x = world(shot.x);
            let z = world(shot.y);
            DrawModelEx(
                self.meshes.cube,
                vec3(x, 0.22, z),
                UP,
                0.0,
                vec3(0.18, 0.11, 0.32),
                Color::hex(tint),
            );
            DrawLine3D(
                vec3(x, 0.18, z),
                vec3(x - world(shot.vx) * 4.0, 0.18, z - world(shot.vy) * 4.0),
                Color {
                    a: 105,
                    ..Color::hex(tint)
                },
            );
        }
        for core in &snapshot.cores {
            self.draw_core(
                core.x,
                core.y,
                world(core.radius),
                snapshot.tick,
                core.burst,
                tier,
            );
        }
        self.draw_event_particles(snapshot, tier);
        if snapshot.skiff.immunity > 0 && snapshot.tick % 8 < 4 {
            let x = world(snapshot.skiff.x);
            let z = world(snapshot.skiff.y);
            DrawSphere(
                vec3(x, 0.4, z),
                arena.min(17.5) * 0.026,
                Color {
                    a: 115,
                    ..Color::hex(0x9ceeff)
                },
            );
        }
    }

    fn draw_skiff(&self, snapshot: &GameSnapshot, tier: Tier) {
        let x = world(snapshot.skiff.x);
        let z = world(snapshot.skiff.y);
        let heading = snapshot.skiff.heading as f32 / 65_536.0 * 360.0;
        rlPushMatrix();
        rlTranslatef(x, 0.48, z);
        rlRotatef(heading, 0.0, 1.0, 0.0);
        let hull = if tier == Tier::Ultra {
            0xc3e6e7
        } else {
            0x72aeb5
        };
        DrawModelEx(
            self.meshes.cube,
            vec3(0.0, 0.0, 0.0),
            UP,
            0.0,
            vec3(0.75, 0.23, 0.43),
            Color::hex(hull),
        );
        DrawTriangle3D(
            vec3(0.75, 0.04, 0.0),
            vec3(-0.2, 0.04, -0.28),
            vec3(-0.2, 0.04, 0.28),
            Color::hex(0xe4f6ed),
        );
        DrawTriangle3D(
            vec3(-0.35, 0.02, -0.20),
            vec3(-0.68, 0.02, -0.42),
            vec3(0.18, 0.02, -0.18),
            Color::hex(0x365568),
        );
        DrawTriangle3D(
            vec3(-0.35, 0.02, 0.20),
            vec3(0.18, 0.02, 0.18),
            vec3(-0.68, 0.02, 0.42),
            Color::hex(0x365568),
        );
        if tier == Tier::Ultra {
            DrawModelEx(
                self.meshes.cube,
                vec3(-0.2, 0.15, 0.0),
                UP,
                0.0,
                vec3(0.32, 0.12, 0.27),
                Color::hex(0x182b3c),
            );
            DrawModelEx(
                self.meshes.cube,
                vec3(-0.65, -0.04, 0.0),
                UP,
                0.0,
                vec3(0.28, 0.1, 0.12),
                Color::hex(0xff9a5c),
            );
            for side in [-1.0, 1.0] {
                DrawModelEx(
                    self.meshes.cube,
                    vec3(-0.17, 0.17, side * 0.17),
                    UP,
                    0.0,
                    vec3(0.23, 0.025, 0.025),
                    Color::hex(0x4af2dc),
                );
            }
        }
        rlPopMatrix();
    }

    fn draw_meteor(&self, meteor: &Meteor, tier: Tier) {
        let (radius, size) = match meteor.size {
            GameplayMeteorSize::Large => (1.6, meshes::MeteorSize::Large),
            GameplayMeteorSize::Medium => (0.85, meshes::MeteorSize::Medium),
            GameplayMeteorSize::Small => (0.42, meshes::MeteorSize::Small),
        };
        let profile = meshes::profile(size, tier.quality());
        let sphere = match tier {
            Tier::Ultra => self
                .meshes
                .sphere_ultra
                .unwrap_or(self.meshes.sphere_high.unwrap_or(self.meshes.sphere_low)),
            Tier::High => self.meshes.sphere_high.unwrap_or(self.meshes.sphere_low),
            Tier::Medium => self.meshes.sphere_medium.unwrap_or(self.meshes.sphere_low),
            Tier::Low => self.meshes.sphere_low,
        };
        let x = world(meteor.x);
        let z = world(meteor.y);
        let turn = meteor.heading as f32 / 65_536.0 * 360.0
            + meteor.age as f32 * meteor.spin as f32 * 0.015;
        let rock_color = if meteor.anchor { 0x736d73 } else { 0x69757d };
        DrawModelEx(
            sphere,
            vec3(x, radius, z),
            UP,
            turn,
            vec3(radius * 2.0, radius * 2.0, radius * 2.0),
            Color::hex(rock_color),
        );
        if meteor.has_core {
            set_emission(self.lit.shader, self.lit.emission, [0.42, 0.12, 0.035]);
            DrawModelEx(
                sphere,
                vec3(x, radius, z),
                UP,
                -turn * 1.3,
                vec3(radius * 1.22, radius * 1.22, radius * 1.22),
                Color {
                    a: 85,
                    ..Color::hex(0xff9c58)
                },
            );
            set_emission(self.lit.shader, self.lit.emission, [0.0; 3]);
            draw_ring_at(
                x,
                z,
                radius * 1.15,
                0.025,
                18,
                Color {
                    a: 190,
                    ..Color::hex(0xffaa64)
                },
            );
        }
        self.draw_seams(meteor, tier, radius, turn, profile.seam_bands);
        if tier == Tier::Ultra && meteor.anchor {
            for shard in 0..5 {
                let angle = meteor.age as f32 * 0.025 + shard as f32 * TAU / 5.0;
                let at = vec3(
                    x + angle.cos() * radius * 1.3,
                    radius + 0.25,
                    z + angle.sin() * radius * 1.3,
                );
                DrawModelEx(
                    self.meshes.sphere_high.unwrap_or(sphere),
                    at,
                    UP,
                    angle.to_degrees(),
                    vec3(0.23, 0.36, 0.23),
                    Color::hex(0xb78f70),
                );
            }
        }
    }

    fn draw_seams(&self, meteor: &Meteor, tier: Tier, radius: f32, turn: f32, bands: u8) {
        if bands == 0 {
            return;
        }
        let x = world(meteor.x);
        let z = world(meteor.y);
        for band in 0..bands {
            let angle = (turn + band as f32 * 180.0 / bands as f32).to_radians();
            let y = radius + if tier == Tier::Ultra { 0.08 } else { 0.06 };
            let start = vec3(x - angle.cos() * radius, y, z - angle.sin() * radius);
            let end = vec3(x + angle.cos() * radius, y, z + angle.sin() * radius);
            DrawLine3D(
                start,
                end,
                Color {
                    a: 150,
                    ..Color::hex(0xc3ac91)
                },
            );
        }
    }

    fn draw_core(&self, raw_x: i32, raw_y: i32, radius: f32, tick: u64, burst: bool, tier: Tier) {
        let x = world(raw_x);
        let z = world(raw_y);
        let pulse = 0.9 + 0.1 * (tick as f32 * 0.12).sin();
        let color = if burst { 0x67a5ff } else { 0xffa35f };
        let light = if burst {
            [0.13, 0.24, 0.75]
        } else {
            [0.75, 0.23, 0.05]
        };
        set_emission(self.lit.shader, self.lit.emission, light);
        DrawSphere(vec3(x, 0.55, z), 0.25 * pulse, Color::hex(color));
        set_emission(self.lit.shader, self.lit.emission, [0.0; 3]);
        let sides = if tier == Tier::Ultra { 64 } else { 32 };
        draw_ring_at(
            x,
            z,
            (0.68 * pulse).min(radius.max(0.7)),
            0.035,
            sides,
            Color {
                a: 210,
                ..Color::hex(color)
            },
        );
        if tier == Tier::Ultra {
            draw_vertical_ring(
                x,
                z,
                0.48 * pulse,
                36,
                Color {
                    a: 150,
                    ..Color::hex(color)
                },
            );
        }
    }

    fn draw_contact_shadow(&self, snapshot: &GameSnapshot) {
        let x = world(snapshot.skiff.x);
        let z = world(snapshot.skiff.y);
        BeginBlendMode(BLEND_ALPHA);
        for (size, alpha) in [(1.8, 20), (1.3, 32), (0.85, 44)] {
            DrawModelEx(
                self.meshes.sphere_high.unwrap_or(self.meshes.sphere_low),
                vec3(x, 0.045, z),
                UP,
                0.0,
                vec3(size, 0.035, size * 0.7),
                Color {
                    a: alpha,
                    ..Color::BLACK
                },
            );
        }
        for meteor in snapshot.meteors.iter().filter(|meteor| meteor.anchor) {
            let at = vec3(world(meteor.x), 0.035, world(meteor.y));
            DrawModelEx(
                self.meshes.sphere_high.unwrap_or(self.meshes.sphere_low),
                at,
                UP,
                0.0,
                vec3(4.0, 0.05, 3.0),
                Color {
                    a: 36,
                    ..Color::BLACK
                },
            );
        }
        EndBlendMode();
    }

    fn draw_event_particles(&self, snapshot: &GameSnapshot, tier: Tier) {
        let count = match tier {
            Tier::Low => 4,
            Tier::Medium => 8,
            Tier::High | Tier::Ultra => 32,
        };
        let center = vec3(world(snapshot.skiff.x), 0.42, world(snapshot.skiff.y));
        for (event_index, event) in snapshot.events.iter().enumerate() {
            let color = match event {
                GameEvent::PulseFired => 0x72f2e7,
                GameEvent::MeteorHit => 0xffc06d,
                GameEvent::CoreReveal | GameEvent::GravityBurst => 0xff8c5e,
                _ => continue,
            };
            for particle in 0..count {
                let phase = snapshot.tick as f32 * 0.12
                    + event_index as f32 * 0.67
                    + particle as f32 * TAU / count as f32;
                let radius = 0.32 + (particle % 5) as f32 * 0.11;
                let at = vec3(
                    center.x + phase.cos() * radius,
                    center.y + (particle % 3) as f32 * 0.12,
                    center.z + phase.sin() * radius,
                );
                let size = if tier == Tier::Ultra { 0.09 } else { 0.055 };
                DrawCube(
                    at,
                    size,
                    size,
                    size,
                    Color {
                        a: 205,
                        ..Color::hex(color)
                    },
                );
            }
        }
    }
}
