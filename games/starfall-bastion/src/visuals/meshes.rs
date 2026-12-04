use crate::gameplay::{
    GameSnapshot, Polarity,
    entities::{EnemyKind, Projectile},
};
use raylib::*;

use super::{QualityTier, scene::Palette, shaders};

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const INTERCEPTOR_Z: f32 = -8.0;
const FLOOR_Y: f32 = -0.55;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Silhouette {
    #[default]
    Interceptor,
    Prism,
    Needle,
    Bulwark,
    Leader,
}

pub struct Meshes {
    pub(super) shader: Shader,
    emissive: i32,
    pub(super) reflection_enabled: i32,
    shadow_shader: Shader,
    shadow_valid: bool,
    cube: Model,
    sphere: Model,
    high_sphere: Model,
    cone: Model,
    ring: Model,
    floor: Model,
    shadow: Model,
}

impl Meshes {
    pub fn new(shader: Shader) -> Self {
        let shadow_shader =
            LoadShaderFromMemory(Some(shaders::SHADOW_VERTEX), shaders::SHADOW_FRAGMENT);
        let shadow_valid = GetShaderLocation(shadow_shader, c"colDiffuse") >= 0;
        let model = |mesh| {
            let mut model = LoadModelFromMesh(mesh);
            model.set_shader(shader);
            model
        };
        let mut shadow = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
        if shadow_valid {
            shadow.set_shader(shadow_shader);
        }
        Self {
            shader,
            emissive: GetShaderLocation(shader, c"emissive"),
            reflection_enabled: GetShaderLocation(shader, c"reflectionEnabled"),
            shadow_shader,
            shadow_valid,
            cube: model(GenMeshCube(1.0, 1.0, 1.0)),
            sphere: model(GenMeshSphere(0.5, 8, 12)),
            high_sphere: model(GenMeshSphere(0.5, 24, 36)),
            cone: model(GenMeshCone(0.5, 1.0, 8)),
            ring: model(GenMeshCylinder(0.5, 0.08, 24)),
            floor: model(GenMeshPlane(16.0, 32.0, 1, 1)),
            shadow,
        }
    }

    pub fn ultra_ready(&self) -> bool {
        self.shadow_valid
    }

    pub fn set_reflection(&mut self, texture: Texture) {
        self.floor.set_texture(MATERIAL_MAP_SPECULAR, texture);
    }

    pub(super) fn draw_world(
        &self,
        game: &GameSnapshot,
        tier: QualityTier,
        frame: u32,
        camera: Camera3D,
        palette: Palette,
        reflection: bool,
    ) {
        ClearBackground(Color::hex(palette.sky));
        BeginMode3D(camera);
        self.set_reflection_enabled(false);
        super::arena::draw_stars(frame, palette);
        super::arena::draw_architecture(self, frame, palette, tier);
        let mut floor_tint = Color::hex(palette.deck);
        if reflection {
            floor_tint.a = if tier == QualityTier::Ultra { 220 } else { 185 };
            self.set_reflection_enabled(true);
        }
        DrawModelEx(
            self.floor,
            vec3(0.0, FLOOR_Y, 2.0),
            UP,
            0.0,
            vec3(1.0, 1.0, 1.0),
            floor_tint,
        );
        self.set_reflection_enabled(false);
        self.draw_deck_lines(frame, palette);
        super::arena::draw_shield(self, game, palette, tier);
        self.draw_entities(game, palette, tier, frame);
        EndMode3D();
    }

    pub(super) fn draw_reflected_objects(
        &self,
        game: &GameSnapshot,
        tier: QualityTier,
        frame: u32,
        palette: Palette,
    ) {
        self.set_reflection_enabled(false);
        super::arena::draw_shield(self, game, palette, tier);
        self.draw_entities(game, palette, tier, frame);
    }

    fn draw_deck_lines(&self, frame: u32, palette: Palette) {
        for side in [-1.0, 1.0] {
            self.block(
                vec3(side * 7.15, FLOOR_Y + 0.025, 1.0),
                vec3(0.045, 0.03, 30.0),
                Color::hex(if side < 0.0 {
                    palette.solar
                } else {
                    palette.void
                }),
            );
        }
        for index in 0..12 {
            let z = -12.0 + index as f32 * 2.5;
            let alpha = if frame % 90 < 45 { 105 } else { 70 };
            self.block(
                vec3(0.0, FLOOR_Y + 0.02, z),
                vec3(14.1, 0.025, 0.035),
                Color {
                    a: alpha,
                    ..Color::hex(0x7094ae)
                },
            );
        }
    }

    fn draw_entities(&self, game: &GameSnapshot, palette: Palette, tier: QualityTier, frame: u32) {
        self.draw_interceptor(game, palette, tier, frame);
        for enemy in game.entities.enemies.iter().filter(|enemy| enemy.active) {
            let x = enemy.x_q8 as f32 / 256.0;
            let z = enemy.z_q8 as f32 / 256.0;
            if tier == QualityTier::Ultra {
                self.draw_shadow(x, z, 0.98, 0.58);
                self.draw_enemy_ultra(enemy.kind, x, z, palette, frame);
            } else {
                self.draw_enemy(enemy.kind, x, z, palette);
            }
        }
        self.draw_projectiles(&game.entities.player_bolts, palette.solar, tier);
        self.draw_projectiles(&game.entities.enemy_bolts, palette.enemy, tier);
        if game.player.beam_ticks_remaining > 0 {
            self.set_emissive([1.0, 0.7, 0.18]);
            self.block(
                vec3(game.player.beam_x_q8 as f32 / 256.0, 0.18, 2.0),
                vec3(1.15, 0.09, 29.0),
                Color {
                    a: 185,
                    ..Color::hex(palette.solar)
                },
            );
            self.set_emissive([0.0; 3]);
        }
    }

    fn draw_interceptor(
        &self,
        game: &GameSnapshot,
        palette: Palette,
        tier: QualityTier,
        frame: u32,
    ) {
        let x = game.player.interceptor_x_q16 as f32 / 65536.0;
        let z = INTERCEPTOR_Z;
        let color = match game.player.polarity {
            Polarity::Solar => palette.solar,
            Polarity::Void => palette.void,
        };
        if tier == QualityTier::Ultra {
            self.draw_shadow(x, z, 1.5, 0.8);
            self.draw_ultra_craft(x, z, color, frame);
        } else {
            self.block(
                vec3(x, 0.42, z),
                vec3(1.28, 0.27, 1.78),
                Color::hex(0xa6c4d6),
            );
            self.block(
                vec3(x, 0.56, z + 0.12),
                vec3(0.52, 0.27, 0.88),
                Color::hex(color),
            );
            self.block(
                vec3(x - 0.9, 0.31, z + 0.25),
                vec3(0.66, 0.11, 0.9),
                Color::hex(0x637b91),
            );
            self.block(
                vec3(x + 0.9, 0.31, z + 0.25),
                vec3(0.66, 0.11, 0.9),
                Color::hex(0x637b91),
            );
            self.set_emissive([0.4, 0.12, 0.025]);
            self.block(
                vec3(x, 0.22, z - 0.88),
                vec3(0.48, 0.08, 0.26),
                Color::hex(color),
            );
            self.set_emissive([0.0; 3]);
        }
    }

    fn draw_enemy(&self, kind: EnemyKind, x: f32, z: f32, palette: Palette) {
        let color = match kind {
            EnemyKind::Prism => palette.enemy,
            EnemyKind::Needle => 0x91c8ff,
            EnemyKind::Bulwark => 0xd1a5ff,
            EnemyKind::Leader => 0xff8e62,
        };
        let size = if kind == EnemyKind::Leader {
            1.25
        } else {
            0.74
        };
        match kind {
            EnemyKind::Needle => DrawModelEx(
                self.cone,
                vec3(x, 0.57, z),
                UP,
                0.0,
                vec3(0.8, 1.0, 0.8),
                Color::hex(color),
            ),
            EnemyKind::Leader => {
                self.block(vec3(x, 0.72, z), vec3(3.2, 0.72, 1.1), Color::hex(color));
                self.block(vec3(x, 1.1, z), vec3(1.1, 0.3, 0.9), Color::hex(0xffd797));
            }
            _ => self.block(vec3(x, 0.45, z), vec3(size, 0.72, size), Color::hex(color)),
        }
    }

    fn draw_enemy_ultra(&self, kind: EnemyKind, x: f32, z: f32, palette: Palette, frame: u32) {
        let color = if kind == EnemyKind::Leader {
            0xffa65e
        } else {
            palette.enemy
        };
        if kind == EnemyKind::Leader {
            self.block(
                vec3(x, 0.84, z),
                vec3(3.25, 0.62, 1.22),
                Color::hex(0x8c4c58),
            );
            for side in [-1.0, 0.0, 1.0] {
                self.block(
                    vec3(x + side * 0.98, 1.26, z),
                    vec3(0.82, 0.28, 0.9),
                    Color::hex(color),
                );
                self.block(
                    vec3(x + side * 0.98, 1.42, z),
                    vec3(0.22, 0.055, 0.7),
                    Color::hex(palette.solar),
                );
            }
            return;
        }
        self.block(
            vec3(x, 0.36, z),
            vec3(0.94, 0.18, 0.76),
            Color::hex(0x41566c),
        );
        DrawModelEx(
            self.high_sphere,
            vec3(x, 0.6, z),
            UP,
            (frame % 360) as f32,
            vec3(0.72, 0.54, 0.72),
            Color::hex(color),
        );
        for side in [-1.0, 1.0] {
            self.block(
                vec3(x + side * 0.58, 0.42, z),
                vec3(0.44, 0.12, 0.24),
                Color::hex(palette.void),
            );
        }
    }

    fn draw_ultra_craft(&self, x: f32, z: f32, color: u32, frame: u32) {
        self.block(
            vec3(x, 0.4, z),
            vec3(1.35, 0.22, 1.65),
            Color::hex(0x829bad),
        );
        DrawModelEx(
            self.high_sphere,
            vec3(x, 0.62, z + 0.08),
            UP,
            0.0,
            vec3(0.38, 0.28, 0.62),
            Color::hex(color),
        );
        for side in [-1.0, 1.0] {
            self.block(
                vec3(x + side * 0.92, 0.34, z + 0.18),
                vec3(0.72, 0.1, 0.88),
                Color::hex(0x435b6c),
            );
            self.block(
                vec3(x + side * 0.9, 0.4, z + 0.2),
                vec3(0.56, 0.04, 0.08),
                Color::hex(color),
            );
        }
        DrawModelEx(
            self.ring,
            vec3(x, 0.77, z),
            vec3(1.0, 0.0, 0.0),
            90.0,
            vec3(0.3, 0.3, 0.3),
            Color::hex(0xc5d7e2),
        );
        let pulse = 0.75 + ((frame as f32 * 0.18).sin() + 1.0) * 0.16;
        self.set_emissive([pulse * 0.3, pulse * 0.1, 0.025]);
        DrawModel(self.sphere, vec3(x, 0.3, z - 0.9), 0.18, Color::hex(color));
        self.set_emissive([0.0; 3]);
    }

    fn draw_projectiles(&self, bolts: &[Projectile], color: u32, tier: QualityTier) {
        for bolt in bolts.iter().filter(|bolt| bolt.active) {
            let at = vec3(bolt.x_q8 as f32 / 256.0, 0.57, bolt.z_q8 as f32 / 256.0);
            let glow = match bolt.polarity {
                Polarity::Solar => [1.0, 0.4, 0.06],
                Polarity::Void => [0.08, 0.55, 1.0],
            };
            self.set_emissive(if tier == QualityTier::Low {
                [0.0; 3]
            } else {
                glow
            });
            DrawModel(
                if tier == QualityTier::Ultra {
                    self.high_sphere
                } else {
                    self.sphere
                },
                at,
                if tier == QualityTier::Ultra {
                    0.16
                } else {
                    0.12
                },
                Color::hex(color),
            );
        }
        self.set_emissive([0.0; 3]);
    }

    pub(super) fn draw_shadow(&self, x: f32, z: f32, width: f32, depth: f32) {
        if !self.shadow_valid {
            return;
        }
        rlDisableDepthMask();
        DrawModelEx(
            self.shadow,
            vec3(x, FLOOR_Y + 0.025, z),
            UP,
            0.0,
            vec3(width, 1.0, depth),
            Color {
                a: 155,
                ..Color::BLACK
            },
        );
        rlEnableDepthMask();
    }

    pub(super) fn block(&self, at: Vector3, size: Vector3, color: Color) {
        DrawModelEx(self.cube, at, UP, 0.0, size, color);
    }

    pub(super) fn set_emissive(&self, value: [f32; 3]) {
        if self.emissive >= 0 {
            SetShaderValue(self.shader, self.emissive, &value);
        }
    }

    fn set_reflection_enabled(&self, enabled: bool) {
        if self.reflection_enabled >= 0 {
            SetShaderValue(
                self.shader,
                self.reflection_enabled,
                &(if enabled { 1.0f32 } else { 0.0 }),
            );
        }
    }
}

impl Drop for Meshes {
    fn drop(&mut self) {
        for model in [
            self.cube,
            self.sphere,
            self.high_sphere,
            self.cone,
            self.ring,
            self.floor,
            self.shadow,
        ] {
            UnloadModel(model);
        }
        unsafe {
            unload_shader(self.shadow_shader);
        }
    }
}

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}
