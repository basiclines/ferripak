//! raylib 6.2 for Ferripak games. raylib's C source is compiled into the game and draws with the GPU
//! imports the core gives every game, so games get raylib's meshes, models, shaders, render
//! textures and text without writing their own renderer.
//!
//! The functions keep raylib's names and arguments, so its cheatsheet applies. Call [`InitWindow`]
//! once in `Game::start`, then draw each frame between [`BeginDrawing`] and [`EndDrawing`]. Read the
//! RetroPad with the Ferripak SDK, not raylib's input functions. Game time is one frame per update.

#![allow(non_snake_case)]

use std::ffi::{CStr, c_char, c_void};

/// The size of the picture Ferripak sends to RetroArch.
pub const SCREEN_WIDTH: i32 = 640;
pub const SCREEN_HEIGHT: i32 = 360;

pub const CAMERA_PERSPECTIVE: i32 = 0;
pub const BLEND_ALPHA: i32 = 0;
pub const BLEND_ADDITIVE: i32 = 1;
pub const TEXTURE_FILTER_POINT: i32 = 0;
pub const TEXTURE_FILTER_BILINEAR: i32 = 1;
pub const TEXTURE_FILTER_TRILINEAR: i32 = 2;
pub const TEXTURE_WRAP_REPEAT: i32 = 0;
pub const TEXTURE_WRAP_CLAMP: i32 = 1;
pub const PIXELFORMAT_UNCOMPRESSED_R8G8B8: i32 = 4;
pub const PIXELFORMAT_UNCOMPRESSED_R8G8B8A8: i32 = 7;
pub const MATERIAL_MAP_DIFFUSE: usize = 0;
pub const MATERIAL_MAP_SPECULAR: usize = 1;

pub const fn vec2(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn vec3(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Color = Color::hex(0xffffff);
    pub const BLACK: Color = Color::hex(0x000000);

    /// An opaque colour from 0xRRGGBB.
    pub const fn hex(rgb: u32) -> Color {
        Color { r: (rgb >> 16) as u8, g: (rgb >> 8) as u8, b: rgb as u8, a: 255 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera3D {
    pub position: Vector3,
    pub target: Vector3,
    pub up: Vector3,
    /// The vertical field of view in degrees.
    pub fovy: f32,
    pub projection: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Texture {
    pub id: u32,
    pub width: i32,
    pub height: i32,
    pub mipmaps: i32,
    pub format: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderTexture {
    pub id: u32,
    pub texture: Texture,
    pub depth: Texture,
}

/// A compiled shader program. Load one with [`LoadShaderFromMemory`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Shader {
    id: u32,
    locs: *mut i32,
}

/// Mesh data raylib owns. Make one with a `GenMesh*` function.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Mesh {
    vertex_count: i32,
    triangle_count: i32,
    vertices: *mut f32,
    texcoords: *mut f32,
    texcoords2: *mut f32,
    normals: *mut f32,
    tangents: *mut f32,
    colors: *mut u8,
    indices: *mut u16,
    bone_count: i32,
    bone_indices: *mut u8,
    bone_weights: *mut f32,
    anim_vertices: *mut f32,
    anim_normals: *mut f32,
    vao_id: u32,
    vbo_id: *mut u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct MaterialMap {
    texture: Texture,
    color: Color,
    value: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Material {
    shader: Shader,
    maps: *mut MaterialMap,
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct ModelSkeleton {
    bone_count: u32,
    bones: *mut c_void,
    bind_pose: *mut c_void,
}

/// Meshes with their materials. Make one with [`LoadModelFromMesh`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Model {
    transform: [f32; 16],
    mesh_count: i32,
    material_count: i32,
    meshes: *mut Mesh,
    materials: *mut Material,
    mesh_material: *mut i32,
    skeleton: ModelSkeleton,
    current_pose: *mut c_void,
    bone_matrices: *mut c_void,
}

impl Model {
    /// Draws every material of this model with `shader`.
    pub fn set_shader(&mut self, shader: Shader) {
        for index in 0..self.material_count as usize {
            // LoadModelFromMesh allocates material_count materials.
            unsafe { (*self.materials.add(index)).shader = shader };
        }
    }

    /// Binds `texture` to material map slot `map` (for example [`MATERIAL_MAP_DIFFUSE`]).
    pub fn set_texture(&mut self, map: usize, texture: Texture) {
        for index in 0..self.material_count as usize {
            unsafe {
                let material = self.materials.add(index);
                (*(*material).maps.add(map)).texture = texture;
            }
        }
    }
}

/// A value [`SetShaderValue`] can upload, with its raylib uniform type.
pub trait UniformValue {
    const KIND: i32;
}
impl UniformValue for f32 {
    const KIND: i32 = 0;
}
impl UniformValue for [f32; 2] {
    const KIND: i32 = 1;
}
impl UniformValue for [f32; 3] {
    const KIND: i32 = 2;
}
impl UniformValue for [f32; 4] {
    const KIND: i32 = 3;
}
impl UniformValue for i32 {
    const KIND: i32 = 4;
}

unsafe extern "C" {
    #[link_name = "FerripakBeginDrawing"]
    pub safe fn BeginDrawing();
    pub safe fn EndDrawing();
    pub safe fn ClearBackground(color: Color);
    pub safe fn BeginMode3D(camera: Camera3D);
    pub safe fn EndMode3D();
    pub safe fn BeginTextureMode(target: RenderTexture);
    pub safe fn EndTextureMode();
    pub safe fn BeginShaderMode(shader: Shader);
    pub safe fn EndShaderMode();
    pub safe fn BeginBlendMode(mode: i32);
    pub safe fn EndBlendMode();

    pub safe fn DrawRectangle(x: i32, y: i32, width: i32, height: i32, color: Color);
    pub safe fn DrawRectangleLines(x: i32, y: i32, width: i32, height: i32, color: Color);
    pub safe fn DrawLine(start_x: i32, start_y: i32, end_x: i32, end_y: i32, color: Color);
    pub safe fn DrawLineEx(start: Vector2, end: Vector2, thick: f32, color: Color);
    pub safe fn DrawCircle(center_x: i32, center_y: i32, radius: f32, color: Color);
    pub safe fn DrawCircleV(center: Vector2, radius: f32, color: Color);
    pub safe fn DrawTriangle(v1: Vector2, v2: Vector2, v3: Vector2, color: Color);
    pub safe fn DrawCube(position: Vector3, width: f32, height: f32, length: f32, color: Color);
    pub safe fn DrawSphere(center: Vector3, radius: f32, color: Color);
    pub safe fn DrawCylinder(position: Vector3, radius_top: f32, radius_bottom: f32, height: f32, slices: i32, color: Color);
    pub safe fn DrawCylinderEx(start: Vector3, end: Vector3, start_radius: f32, end_radius: f32, sides: i32, color: Color);
    pub safe fn DrawLine3D(start: Vector3, end: Vector3, color: Color);
    pub safe fn DrawTriangle3D(v1: Vector3, v2: Vector3, v3: Vector3, color: Color);
    pub safe fn DrawTexturePro(texture: Texture, source: Rectangle, dest: Rectangle, origin: Vector2, rotation: f32, tint: Color);

    pub safe fn GenMeshCube(width: f32, height: f32, length: f32) -> Mesh;
    pub safe fn GenMeshSphere(radius: f32, rings: i32, slices: i32) -> Mesh;
    pub safe fn GenMeshCylinder(radius: f32, height: f32, slices: i32) -> Mesh;
    pub safe fn GenMeshCone(radius: f32, height: f32, slices: i32) -> Mesh;
    pub safe fn GenMeshPlane(width: f32, length: f32, res_x: i32, res_z: i32) -> Mesh;
    pub safe fn LoadModelFromMesh(mesh: Mesh) -> Model;
    pub safe fn UnloadModel(model: Model);
    pub safe fn DrawModel(model: Model, position: Vector3, scale: f32, tint: Color);
    /// Draws `model` turned `angle` degrees around `axis`, then scaled per axis.
    pub safe fn DrawModelEx(model: Model, position: Vector3, axis: Vector3, angle: f32, scale: Vector3, tint: Color);
    pub safe fn LoadRenderTexture(width: i32, height: i32) -> RenderTexture;
    pub safe fn UnloadRenderTexture(target: RenderTexture);
    pub safe fn UnloadTexture(texture: Texture);
    pub safe fn GetScreenWidth() -> i32;
    pub safe fn GetScreenHeight() -> i32;
    /// Sets how `texture` is sampled between its texels, such as [`TEXTURE_FILTER_BILINEAR`].
    pub safe fn SetTextureFilter(texture: Texture, filter: i32);
    pub safe fn SetTextureWrap(texture: Texture, wrap: i32);

    /// rlgl's matrix stack: transforms the models drawn before the matching [`rlPopMatrix`].
    pub safe fn rlPushMatrix();
    pub safe fn rlPopMatrix();
    pub safe fn rlTranslatef(x: f32, y: f32, z: f32);
    /// Rotates by `angle` degrees around the axis (x, y, z).
    pub safe fn rlRotatef(angle: f32, x: f32, y: f32, z: f32);
    pub safe fn rlScalef(x: f32, y: f32, z: f32);
    /// Draws both sides of triangles, such as those of a mirrored model, which wind the other way.
    pub safe fn rlDisableBackfaceCulling();
    pub safe fn rlEnableBackfaceCulling();
    /// Stops drawing from writing depth, for see-through effects such as glowing particles.
    pub safe fn rlDisableDepthMask();
    pub safe fn rlEnableDepthMask();
    pub safe fn rlDisableDepthTest();
    pub safe fn rlEnableDepthTest();
    pub safe fn rlDrawRenderBatchActive();
    pub safe fn rlSetClipPlanes(near_plane: f64, far_plane: f64);
}

#[repr(C)]
struct Image {
    data: *mut c_void,
    width: i32,
    height: i32,
    mipmaps: i32,
    format: i32,
}

mod ffi {
    use super::*;

    unsafe extern "C" {
        pub fn InitWindow(width: i32, height: i32, title: *const c_char);
        pub fn DrawText(text: *const c_char, x: i32, y: i32, size: i32, color: Color);
        pub fn MeasureText(text: *const c_char, size: i32) -> i32;
        pub fn LoadShaderFromMemory(vertex: *const c_char, fragment: *const c_char) -> Shader;
        pub fn GetShaderLocation(shader: Shader, name: *const c_char) -> i32;
        pub fn SetShaderValue(shader: Shader, location: i32, value: *const c_void, kind: i32);
        pub fn MemAlloc(size: u32) -> *mut c_void;
        pub fn UploadMesh(mesh: *mut Mesh, dynamic: bool);
        pub fn LoadTextureFromImage(image: Image) -> Texture;
    }
}

/// Uploads a custom triangle mesh to the GPU. Always populates positions, normals and UVs so
/// raylib's GLES2 `DrawMesh` never leaves an enabled attribute unbound.
pub fn upload_mesh(
    positions: &[f32],
    normals: &[f32],
    texcoords: &[f32],
    colors: Option<&[u8]>,
    indices: Option<&[u16]>,
) -> Mesh {
    let vertex_count = positions.len() / 3;
    assert_eq!(positions.len(), vertex_count * 3);
    assert_eq!(normals.len(), vertex_count * 3);
    assert_eq!(texcoords.len(), vertex_count * 2);
    if let Some(c) = colors {
        assert_eq!(c.len(), vertex_count * 4);
    }
    let triangle_count = match indices {
        Some(idx) => {
            assert!(idx.len().is_multiple_of(3));
            idx.len() / 3
        }
        None => {
            assert!(vertex_count.is_multiple_of(3));
            vertex_count / 3
        }
    };
    unsafe fn alloc_copy<T: Copy>(slice: &[T]) -> *mut T {
        let bytes = std::mem::size_of_val(slice);
        let ptr = unsafe { ffi::MemAlloc(bytes as u32) }.cast::<T>();
        if !slice.is_empty() {
            unsafe { std::ptr::copy_nonoverlapping(slice.as_ptr(), ptr, slice.len()) };
        }
        ptr
    }
    let mut mesh = Mesh {
        vertex_count: vertex_count as i32,
        triangle_count: triangle_count as i32,
        vertices: unsafe { alloc_copy(positions) },
        texcoords: unsafe { alloc_copy(texcoords) },
        texcoords2: std::ptr::null_mut(),
        normals: unsafe { alloc_copy(normals) },
        tangents: std::ptr::null_mut(),
        colors: colors.map_or(std::ptr::null_mut(), |c| unsafe { alloc_copy(c) }),
        indices: indices.map_or(std::ptr::null_mut(), |i| unsafe { alloc_copy(i) }),
        bone_count: 0,
        bone_indices: std::ptr::null_mut(),
        bone_weights: std::ptr::null_mut(),
        anim_vertices: std::ptr::null_mut(),
        anim_normals: std::ptr::null_mut(),
        vao_id: 0,
        vbo_id: std::ptr::null_mut(),
    };
    unsafe { ffi::UploadMesh(&mut mesh, false) };
    mesh
}

/// Uploads tightly packed RGBA8 pixel data (optionally with consecutive mipmap levels) to the GPU.
pub fn load_texture_rgba(width: i32, height: i32, rgba: &[u8], mipmaps: i32) -> Texture {
    let image = Image {
        data: rgba.as_ptr() as *mut c_void,
        width,
        height,
        mipmaps: mipmaps.max(1),
        format: PIXELFORMAT_UNCOMPRESSED_R8G8B8A8,
    };
    unsafe { ffi::LoadTextureFromImage(image) }
}

/// Uploads tightly packed RGB8 pixel data (optionally with consecutive mipmap levels) to the GPU.
pub fn load_texture_rgb(width: i32, height: i32, rgb: &[u8], mipmaps: i32) -> Texture {
    let image = Image {
        data: rgb.as_ptr() as *mut c_void,
        width,
        height,
        mipmaps: mipmaps.max(1),
        format: PIXELFORMAT_UNCOMPRESSED_R8G8B8,
    };
    unsafe { ffi::LoadTextureFromImage(image) }
}

/// Sets up raylib's GPU state for the screen. Call it once, in `Game::start`.
pub fn InitWindow() {
    unsafe { ffi::InitWindow(SCREEN_WIDTH, SCREEN_HEIGHT, c"".as_ptr()) }
}

/// Live framebuffer width in pixels (changes when RetroArch's resolution Core Option changes).
pub fn screen_width() -> i32 {
    GetScreenWidth().max(1)
}

/// Live framebuffer height in pixels (changes when RetroArch's resolution Core Option changes).
pub fn screen_height() -> i32 {
    GetScreenHeight().max(1)
}

/// Scales 2D drawing from the virtual 640x360 HUD grid to the active framebuffer resolution.
pub fn begin_virtual_2d() {
    rlDrawRenderBatchActive();
    rlPushMatrix();
    let (w, h) = (screen_width(), screen_height());
    if w != SCREEN_WIDTH || h != SCREEN_HEIGHT {
        rlScalef(w as f32 / SCREEN_WIDTH as f32, h as f32 / SCREEN_HEIGHT as f32, 1.0);
    }
}

/// Restores the 2D matrix after [`begin_virtual_2d`].
pub fn end_virtual_2d() {
    rlDrawRenderBatchActive();
    rlPopMatrix();
}

/// Draws text in raylib's built-in pixel font, `size` pixels tall.
pub fn DrawText(text: &CStr, x: i32, y: i32, size: i32, color: Color) {
    unsafe { ffi::DrawText(text.as_ptr(), x, y, size, color) }
}

pub fn MeasureText(text: &CStr, size: i32) -> i32 {
    unsafe { ffi::MeasureText(text.as_ptr(), size) }
}

/// Compiles GLSL ES 1.00 (`#version 100`) shaders. raylib binds its usual attribute and uniform
/// names, such as `vertexPosition`, `vertexNormal`, `mvp`, `matModel` and `colDiffuse`. Without a
/// vertex shader, raylib's own passes `fragTexCoord` and `fragColor`, as post-processing needs.
pub fn LoadShaderFromMemory(vertex: Option<&CStr>, fragment: &CStr) -> Shader {
    unsafe { ffi::LoadShaderFromMemory(vertex.map_or(std::ptr::null(), CStr::as_ptr), fragment.as_ptr()) }
}

pub fn GetShaderLocation(shader: Shader, name: &CStr) -> i32 {
    unsafe { ffi::GetShaderLocation(shader, name.as_ptr()) }
}

pub fn SetShaderValue<T: UniformValue>(shader: Shader, location: i32, value: &T) {
    unsafe { ffi::SetShaderValue(shader, location, (value as *const T).cast(), T::KIND) }
}
