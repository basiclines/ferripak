use crate::gameplay::{
    entities::Position,
    stages::{BOARD_COLUMNS, BOARD_ROWS},
};

#[cfg(target_arch = "wasm32")]
use super::QualityTier;
#[cfg(target_arch = "wasm32")]
use raylib::*;

#[cfg(target_arch = "wasm32")]
mod entities;
#[cfg(target_arch = "wasm32")]
mod tuning;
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
    ultra_sphere: Model,
    plane: Model,
    cylinder: Model,
    ultra_cylinder: Model,
    shadow: Model,
}

#[cfg(target_arch = "wasm32")]
impl Meshes {
    pub fn new(shader: Option<Shader>, shadow_shader: Option<Shader>) -> Self {
        use tuning::geometry;

        let model = |mesh: Mesh| {
            let mut model = LoadModelFromMesh(mesh);
            if let Some(shader) = shader {
                model.set_shader(shader);
            }
            model
        };
        let mut shadow = LoadModelFromMesh(GenMeshPlane(
            geometry::UNIT,
            geometry::UNIT,
            geometry::PLANE_SUBDIVISIONS,
            geometry::PLANE_SUBDIVISIONS,
        ));
        if let Some(shadow_shader) = shadow_shader {
            shadow.set_shader(shadow_shader);
        }
        Self {
            cube: model(GenMeshCube(geometry::UNIT, geometry::UNIT, geometry::UNIT)),
            sphere: model(GenMeshSphere(
                geometry::SPHERE_RADIUS,
                geometry::SPHERE_RINGS,
                geometry::SPHERE_SLICES,
            )),
            ultra_sphere: model(GenMeshSphere(geometry::SPHERE_RADIUS, 28, 40)),
            plane: model(GenMeshPlane(
                geometry::UNIT,
                geometry::UNIT,
                geometry::PLANE_SUBDIVISIONS,
                geometry::PLANE_SUBDIVISIONS,
            )),
            cylinder: model(GenMeshCylinder(
                geometry::CYLINDER_RADIUS,
                geometry::CYLINDER_HEIGHT,
                geometry::CYLINDER_SLICES,
            )),
            ultra_cylinder: model(GenMeshCylinder(
                geometry::CYLINDER_RADIUS,
                geometry::CYLINDER_HEIGHT,
                24,
            )),
            shadow,
        }
    }

    pub(super) fn detail_sphere(&self, tier: QualityTier) -> Model {
        if tier == QualityTier::Ultra {
            self.ultra_sphere
        } else {
            self.sphere
        }
    }

    pub(super) fn detail_cylinder(&self, tier: QualityTier) -> Model {
        if tier == QualityTier::Ultra {
            self.ultra_cylinder
        } else {
            self.cylinder
        }
    }

    pub fn draw_shadow(&self, x: f32, z: f32, size: f32, alpha: u8) {
        use tuning::geometry;

        DrawModelEx(
            self.shadow,
            vec3(x, geometry::SHADOW_HEIGHT, z),
            vec3(0.0, 1.0, 0.0),
            0.0,
            vec3(
                size,
                geometry::SHADOW_THICKNESS,
                size * geometry::SHADOW_DEPTH_RATIO,
            ),
            Color {
                a: alpha,
                ..Color::BLACK
            },
        );
    }

    pub fn draw_spark(&self, position: [f32; 3], radius: f32, color: u32, life: f32) {
        let color = Color {
            a: (life.clamp(0.0, 1.0) * tuning::fx::COLOR_ALPHA_MAX) as u8,
            ..Color::hex(color)
        };
        self.draw_model(
            self.sphere,
            vec3(position[0], position[1], position[2]),
            vec3(radius, radius, radius),
            color,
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
        UnloadModel(self.ultra_sphere);
        UnloadModel(self.plane);
        UnloadModel(self.cylinder);
        UnloadModel(self.ultra_cylinder);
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
