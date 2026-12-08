use crate::gameplay::Coord;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshKind {
    Well,
    Shard,
}

pub const CELL_SIZE: f32 = 0.88;
pub const FLOOR_Y: f32 = 0.02;

pub const fn cell_center(cell: Coord) -> [f32; 3] {
    [
        cell.x as f32 - 3.5,
        cell.y as f32 + 0.48,
        cell.z as f32 - 3.5,
    ]
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use raylib::*;

    use crate::gameplay::Coord;

    use super::{CELL_SIZE, FLOOR_Y, cell_center};

    pub struct Meshes {
        cube: Model,
        crystal: Model,
        sphere: Model,
        floor: Model,
    }

    impl Meshes {
        pub fn new(shader: Shader, shader_ready: bool) -> Self {
            let mut cube = LoadModelFromMesh(GenMeshCube(1.0, 1.0, 1.0));
            let mut crystal = LoadModelFromMesh(GenMeshCylinder(0.42, 0.82, 6));
            let mut sphere = LoadModelFromMesh(GenMeshSphere(0.5, 10, 14));
            let mut floor = LoadModelFromMesh(GenMeshCube(1.0, 1.0, 1.0));
            if shader_ready {
                cube.set_shader(shader);
                crystal.set_shader(shader);
                sphere.set_shader(shader);
                floor.set_shader(shader);
            }
            Self {
                cube,
                crystal,
                sphere,
                floor,
            }
        }

        pub fn draw_cube(&self, at: [f32; 3], size: [f32; 3], color: Color) {
            draw_model(self.cube, at, size, color);
        }

        pub fn draw_floor(&mut self, color: Color, reflection: Option<Texture>) {
            if let Some(texture) = reflection {
                self.floor.set_texture(MATERIAL_MAP_SPECULAR, texture);
            }
            draw_model(
                self.floor,
                [0.0, FLOOR_Y - 0.09, 0.0],
                [20.0, 0.18, 20.0],
                color,
            );
        }

        pub fn draw_cell(&self, cell: Coord, color: Color, ultra: bool, accent: Color) {
            let [x, y, z] = cell_center(cell);
            if ultra {
                self.draw_crystal(
                    [x, y, z],
                    [CELL_SIZE * 0.96, CELL_SIZE * 0.96, CELL_SIZE * 0.96],
                    color,
                );
                self.draw_cube(
                    [x, y + CELL_SIZE * 0.22, z],
                    [CELL_SIZE * 0.46, 0.035, CELL_SIZE * 0.60],
                    accent,
                );
            } else {
                self.draw_cube([x, y, z], [CELL_SIZE, CELL_SIZE, CELL_SIZE], color);
            }
        }

        pub fn draw_crystal(&self, at: [f32; 3], size: [f32; 3], color: Color) {
            draw_model(self.crystal, at, size, color);
        }

        pub fn draw_sphere(&self, at: [f32; 3], radius: f32, color: Color) {
            draw_model(self.sphere, at, [radius * 2.0; 3], color);
        }

        pub fn draw_shadow(&self, at: [f32; 3], radius: f32) {
            let tint = Color {
                a: 42,
                ..Color::hex(0x03080d)
            };
            draw_model(self.sphere, at, [radius * 2.0, 0.035, radius * 2.0], tint);
        }

        pub fn draw_backdrop_spire(&self, at: [f32; 3], height: f32, tint: Color) {
            self.draw_crystal(
                [at[0], at[1] + height * 0.5, at[2]],
                [0.46, height, 0.46],
                tint,
            );
            self.draw_sphere([at[0], at[1] + height, at[2]], 0.22, tint);
        }
    }

    impl Drop for Meshes {
        fn drop(&mut self) {
            UnloadModel(self.cube);
            UnloadModel(self.crystal);
            UnloadModel(self.sphere);
            UnloadModel(self.floor);
        }
    }

    fn draw_model(model: Model, at: [f32; 3], scale: [f32; 3], tint: Color) {
        let position = vec3(at[0], at[1], at[2]);
        let size = vec3(scale[0], scale[1], scale[2]);
        DrawModelEx(model, position, vec3(0.0, 1.0, 0.0), 0.0, size, tint);
    }
}

#[cfg(target_arch = "wasm32")]
pub use platform::Meshes;

#[cfg(not(target_arch = "wasm32"))]
pub struct Meshes;
