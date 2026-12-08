use crate::gameplay::{
    entities::Position,
    stages::{BOARD_COLUMNS, BOARD_ROWS},
};

#[cfg(target_arch = "wasm32")]
use crate::gameplay::entities::Direction;

#[cfg(target_arch = "wasm32")]
use raylib::*;

#[cfg(target_arch = "wasm32")]
use super::QualityTier;

#[cfg(target_arch = "wasm32")]
mod world;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshKind {
    Board,
    Moth,
    DuskSprite,
    DewLight,
    PhaseGate,
    Warden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshSpec {
    pub kind: MeshKind,
    pub detail_level: u8,
}

#[cfg(target_arch = "wasm32")]
pub struct Meshes {
    cube: Model,
    sphere: Model,
    plane: Model,
    cylinder: Model,
    shadow: Model,
}

#[cfg(target_arch = "wasm32")]
impl Meshes {
    pub fn new(shader: Option<Shader>, shadow_shader: Option<Shader>) -> Self {
        let model = |mesh: Mesh| {
            let mut model = LoadModelFromMesh(mesh);
            if let Some(shader) = shader {
                model.set_shader(shader);
            }
            model
        };
        let mut shadow = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
        if let Some(shadow_shader) = shadow_shader {
            shadow.set_shader(shadow_shader);
        }
        Self {
            cube: model(GenMeshCube(1.0, 1.0, 1.0)),
            sphere: model(GenMeshSphere(0.5, 10, 14)),
            plane: model(GenMeshPlane(1.0, 1.0, 1, 1)),
            cylinder: model(GenMeshCylinder(0.5, 1.0, 8)),
            shadow,
        }
    }

    pub fn draw_entities(
        &self,
        player: Position,
        heading: Direction,
        hunters: &[Position],
        lights: &[Position],
        gate: Position,
        gate_charge: u8,
        gate_open: bool,
        ribbon: Option<(Position, Direction, u8, f32)>,
        warden_plates: u8,
        tier: QualityTier,
        frame: u32,
        palette: Palette,
    ) {
        let (gx, gz) = world_position(gate);
        self.draw_gate(gx, gz, gate_charge, gate_open, frame, palette);
        for (index, position) in lights.iter().enumerate() {
            let (x, z) = world_position(*position);
            self.draw_dew_light(x, z, frame, index as u32, palette);
        }
        if let Some((origin, direction, length, life)) = ribbon {
            self.draw_ribbon(origin, direction, length, life, palette);
        }
        for (index, position) in hunters.iter().enumerate() {
            let (x, z) = world_position(*position);
            self.draw_dusk_sprite(x, z, index as u32, frame, tier, palette);
        }
        if warden_plates > 0 {
            self.draw_warden(gx, gz, warden_plates, frame, palette);
        }
        let (x, z) = world_position(player);
        self.draw_moth(x, z, heading, frame, tier, palette);
    }

    pub fn draw_shadow(&self, x: f32, z: f32, size: f32, alpha: u8) {
        DrawModelEx(
            self.shadow,
            vec3(x, 0.018, z),
            vec3(0.0, 1.0, 0.0),
            0.0,
            vec3(size, 1.0, size * 0.72),
            Color {
                a: alpha,
                ..Color::BLACK
            },
        );
    }

    pub fn draw_spark(&self, position: [f32; 3], radius: f32, color: u32, life: f32) {
        let color = Color {
            a: (life.clamp(0.0, 1.0) * 255.0) as u8,
            ..Color::hex(color)
        };
        self.draw_model(
            self.sphere,
            vec3(position[0], position[1], position[2]),
            vec3(radius, radius, radius),
            color,
        );
    }

    fn draw_gate(&self, x: f32, z: f32, charge: u8, open: bool, frame: u32, palette: Palette) {
        let gap = if open { 0.7 } else { 0.0 };
        let color = Color {
            a: 220,
            ..Color::hex(if open {
                palette.gate_open
            } else {
                palette.accent
            })
        };
        for side in [-1.0, 1.0] {
            self.draw_model(
                self.cylinder,
                vec3(x + side * (0.44 + gap), 0.56, z),
                vec3(0.14, 1.12, 0.14),
                color,
            );
        }
        self.draw_model(self.cube, vec3(x, 1.09, z), vec3(1.15, 0.13, 0.15), color);
        for index in 0..3 {
            let lit = index < charge as usize;
            let y = 0.34 + index as f32 * 0.25;
            self.draw_model(
                self.sphere,
                vec3(x, y, z - 0.14),
                vec3(0.11, 0.11, 0.11),
                Color::hex(if lit { palette.gate_open } else { palette.dim }),
            );
        }
        if charge > 0 && !open {
            let pulse = 0.18 + (frame as f32 * 0.08).sin().abs() * 0.08;
            self.draw_model(
                self.sphere,
                vec3(x, 0.68, z),
                vec3(pulse, pulse, pulse),
                Color {
                    a: 90,
                    ..Color::hex(palette.gate_open)
                },
            );
        }
    }

    fn draw_dew_light(&self, x: f32, z: f32, frame: u32, index: u32, palette: Palette) {
        let phase = frame as f32 * 0.055 + index as f32 * 1.7;
        let hover = 0.62 + phase.sin() * 0.07;
        let size = 0.22 + phase.cos().abs() * 0.045;
        self.draw_model(
            self.sphere,
            vec3(x, hover, z),
            vec3(size, size * 1.35, size),
            Color::hex(palette.dew),
        );
        self.draw_model(
            self.sphere,
            vec3(x, hover, z),
            vec3(size * 1.8, size * 1.8, size * 1.8),
            Color {
                a: 36,
                ..Color::hex(palette.dew)
            },
        );
    }

    fn draw_ribbon(
        &self,
        origin: Position,
        direction: Direction,
        length: u8,
        life: f32,
        palette: Palette,
    ) {
        let (x, z) = world_position(origin);
        let (dx, dz) = direction.delta();
        let length = length as f32;
        let center = vec3(
            x + dx as f32 * length * 0.5,
            0.09,
            z + dz as f32 * length * 0.5,
        );
        let dimensions = if dx == 0 {
            vec3(0.12, 0.07, length)
        } else {
            vec3(length, 0.07, 0.12)
        };
        let color = Color {
            a: (220.0 * life.clamp(0.0, 1.0)) as u8,
            ..Color::hex(palette.ribbon)
        };
        self.draw_model(self.cube, center, dimensions, color);
        for end in [0.0, length] {
            self.draw_model(
                self.sphere,
                vec3(x + dx as f32 * end, 0.14, z + dz as f32 * end),
                vec3(0.16, 0.16, 0.16),
                color,
            );
        }
    }

    fn draw_dusk_sprite(
        &self,
        x: f32,
        z: f32,
        index: u32,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        let phase = frame as f32 * 0.06 + index as f32 * 2.1;
        let y = 0.46 + phase.sin() * 0.08;
        self.draw_model(
            self.sphere,
            vec3(x, y, z),
            vec3(0.34, 0.42, 0.34),
            Color::hex(palette.sprite),
        );
        for side in [-1.0, 1.0] {
            let wing = Color {
                a: 215,
                ..Color::hex(palette.sprite_wing)
            };
            self.draw_model(
                self.cube,
                vec3(x + side * 0.3, y + 0.08, z),
                vec3(
                    0.42,
                    0.045,
                    if tier == QualityTier::Low { 0.22 } else { 0.36 },
                ),
                wing,
            );
        }
        self.draw_model(
            self.sphere,
            vec3(x, y + 0.32, z),
            vec3(0.075, 0.075, 0.075),
            Color::hex(palette.accent),
        );
    }

    fn draw_moth(
        &self,
        x: f32,
        z: f32,
        heading: Direction,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        let (dx, dz) = heading.delta();
        let yaw = (-(dz as f32)).atan2(dx as f32).to_degrees();
        let bob = 0.68 + (frame as f32 * 0.12).sin() * 0.035;
        let wing = (frame as f32 * 0.32).sin()
            * if tier == QualityTier::Ultra {
                20.0
            } else {
                10.0
            };
        rlPushMatrix();
        rlTranslatef(x, bob, z);
        rlRotatef(yaw, 0.0, 1.0, 0.0);
        self.draw_model(
            self.sphere,
            vec3(0.0, 0.0, 0.0),
            vec3(0.25, 0.20, 0.34),
            Color::hex(palette.moth),
        );
        self.draw_model(
            self.sphere,
            vec3(0.23, -0.025, 0.0),
            vec3(0.13, 0.13, 0.13),
            Color::hex(palette.dew),
        );
        for side in [-1.0, 1.0] {
            rlPushMatrix();
            rlTranslatef(-0.07, 0.07, side * 0.19);
            rlRotatef(wing * side, 1.0, 0.0, 0.0);
            self.draw_model(
                self.cube,
                vec3(-0.12, 0.0, side * 0.34),
                vec3(
                    0.40,
                    0.035,
                    if tier == QualityTier::Low { 0.58 } else { 0.72 },
                ),
                Color {
                    a: 225,
                    ..Color::hex(palette.wing)
                },
            );
            if tier != QualityTier::Low {
                self.draw_model(
                    self.sphere,
                    vec3(-0.28, 0.01, side * 0.57),
                    vec3(0.19, 0.035, 0.24),
                    Color {
                        a: 180,
                        ..Color::hex(palette.accent)
                    },
                );
            }
            rlPopMatrix();
        }
        if tier == QualityTier::Ultra {
            self.draw_model(
                self.cylinder,
                vec3(0.16, 0.17, 0.0),
                vec3(0.025, 0.20, 0.025),
                Color::hex(palette.frame),
            );
            self.draw_model(
                self.sphere,
                vec3(0.20, 0.25, 0.0),
                vec3(0.055, 0.055, 0.055),
                Color::hex(palette.dew),
            );
        }
        rlPopMatrix();
    }

    fn draw_warden(&self, x: f32, z: f32, plates: u8, frame: u32, palette: Palette) {
        let bob = 0.72 + (frame as f32 * 0.045).sin() * 0.05;
        self.draw_model(
            self.sphere,
            vec3(x, bob, z - 1.0),
            vec3(0.68, 0.82, 0.58),
            Color::hex(palette.warden),
        );
        for index in 0..3 {
            let active = index < plates;
            let angle = (index as f32 - 1.0) * 0.48;
            let plate = if active { palette.accent } else { palette.dim };
            self.draw_model(
                self.cube,
                vec3(x + angle, bob + 0.3, z - 0.55),
                vec3(0.36, 0.32, 0.08),
                Color::hex(plate),
            );
        }
        self.draw_model(
            self.sphere,
            vec3(x, bob + 0.7, z - 1.0),
            vec3(0.14, 0.14, 0.14),
            Color::hex(palette.dew),
        );
    }

    fn draw_model(&self, model: Model, position: Vector3, scale: Vector3, color: Color) {
        DrawModelEx(model, position, vec3(0.0, 1.0, 0.0), 0.0, scale, color);
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for Meshes {
    fn drop(&mut self) {
        UnloadModel(self.cube);
        UnloadModel(self.sphere);
        UnloadModel(self.plane);
        UnloadModel(self.cylinder);
        UnloadModel(self.shadow);
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct Palette {
    pub sky: u32,
    pub floor: u32,
    pub grid: u32,
    pub hedge: u32,
    pub hedge_light: u32,
    pub frame: u32,
    pub accent: u32,
    pub gate_open: u32,
    pub dew: u32,
    pub ribbon: u32,
    pub sprite: u32,
    pub sprite_wing: u32,
    pub moth: u32,
    pub wing: u32,
    pub warden: u32,
    pub plant: u32,
    pub dim: u32,
}

pub const fn world_position(position: Position) -> (f32, f32) {
    (
        position.x as f32 / 6_000.0 - (BOARD_COLUMNS as f32 - 1.0) * 0.5,
        position.y as f32 / 6_000.0 - (BOARD_ROWS as f32 - 1.0) * 0.5,
    )
}
