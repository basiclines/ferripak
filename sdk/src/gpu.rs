//! Drawing with OpenGL ES 2.0 shaders, in the style of WebGL 1. Every frame starts from GL's
//! defaults: no program, no buffers, depth test and face culling off.

use crate::math::Mat4;
use crate::sys;

pub use crate::sys::{CULL_FACE, DEPTH_TEST};

/// Vertex or index data stored on the GPU.
pub struct Buffer {
    handle: u32,
    target: u32,
    /// How many values it holds.
    len: usize,
}

impl Buffer {
    pub fn vertices(data: &[f32]) -> Buffer {
        Buffer::new(sys::ARRAY_BUFFER, data.as_ptr().cast(), size_of_val(data), data.len())
    }

    pub fn indices(data: &[u16]) -> Buffer {
        Buffer::new(sys::ELEMENT_ARRAY_BUFFER, data.as_ptr().cast(), size_of_val(data), data.len())
    }

    fn new(target: u32, data: *const u8, bytes: usize, len: usize) -> Buffer {
        let buffer = Buffer { handle: unsafe { sys::create_buffer() }, target, len };
        buffer.bind();
        unsafe { sys::buffer_data(target, data, bytes, sys::STATIC_DRAW) };
        buffer
    }

    /// Replaces a vertex buffer's data, for things that change, like text.
    pub fn update(&mut self, data: &[f32]) {
        self.bind();
        unsafe { sys::buffer_data(self.target, data.as_ptr().cast(), size_of_val(data), sys::DYNAMIC_DRAW) };
        self.len = data.len();
    }

    pub fn bind(&self) {
        unsafe { sys::bind_buffer(self.target, self.handle) };
    }
}

/// A compiled vertex and fragment shader pair, in GLSL ES 1.00.
pub struct Program(u32);

impl Program {
    /// Compiles and links the shaders. A mistake stops the game with GL's message.
    pub fn new(vertex: &str, fragment: &str) -> Program {
        unsafe {
            let vertex = sys::create_shader(sys::VERTEX_SHADER, vertex.as_ptr(), vertex.len());
            let fragment = sys::create_shader(sys::FRAGMENT_SHADER, fragment.as_ptr(), fragment.len());
            Program(sys::create_program(vertex, fragment))
        }
    }

    /// The index of an attribute. Panics if the shader doesn't use it.
    pub fn attribute(&self, name: &str) -> u32 {
        let index = unsafe { sys::attrib_location(self.0, name.as_ptr(), name.len()) };
        u32::try_from(index).unwrap_or_else(|_| panic!("the shader doesn't use attribute {name}"))
    }

    /// A uniform. Setting one the shader doesn't use does nothing.
    pub fn uniform(&self, name: &str) -> Uniform {
        Uniform(unsafe { sys::uniform_location(self.0, name.as_ptr(), name.len()) })
    }

    /// Makes this the program that uniforms and draws use.
    pub fn bind(&self) {
        unsafe { sys::use_program(self.0) };
    }
}

/// A uniform of the bound [`Program`].
#[derive(Clone, Copy)]
pub struct Uniform(i32);

impl Uniform {
    /// Also picks the texture unit a sampler reads.
    pub fn set_i32(self, x: i32) {
        unsafe { sys::uniformiv(self.0, 1, &x, 4) };
    }

    pub fn set_f32(self, x: f32) {
        unsafe { sys::uniform1f(self.0, x) };
    }

    pub fn set_vec3(self, [x, y, z]: [f32; 3]) {
        unsafe { sys::uniform3f(self.0, x, y, z) };
    }

    pub fn set_vec4(self, [x, y, z, w]: [f32; 4]) {
        unsafe { sys::uniform4f(self.0, x, y, z, w) };
    }

    pub fn set_mat4(self, matrix: &Mat4) {
        unsafe { sys::uniform_matrix4fv(self.0, matrix.0.as_ptr(), size_of::<Mat4>()) };
    }
}

/// Feeds attribute `index` from `buffer`: `size` floats per vertex, each vertex `stride` floats
/// apart, starting `offset` floats in.
pub fn attribute(index: u32, buffer: &Buffer, size: i32, stride: i32, offset: u32) {
    buffer.bind();
    const FLOAT: i32 = size_of::<f32>() as i32;
    unsafe { sys::vertex_attrib_pointer(index, size, sys::FLOAT, 0, stride * FLOAT, offset * FLOAT as u32) };
}

/// Stops feeding attribute `index`. Turn a pass's attributes off before drawing with a program
/// that has fewer, or its draws read the old buffers too.
pub fn disable_attribute(index: u32) {
    unsafe { sys::disable_vertex_attrib_array(index) };
}

/// Clears the screen to an RGBA color and resets depth.
pub fn clear([red, green, blue, alpha]: [f32; 4]) {
    unsafe {
        sys::clear_color(red, green, blue, alpha);
        sys::clear(sys::COLOR_BUFFER_BIT | sys::DEPTH_BUFFER_BIT);
    }
}

/// Turns on [`DEPTH_TEST`] or [`CULL_FACE`] for the rest of this frame.
pub fn enable(capability: u32) {
    unsafe { sys::enable(capability) };
}

pub fn disable(capability: u32) {
    unsafe { sys::disable(capability) };
}

/// Draws triangles from the first `count` vertices of the bound attributes, without indices.
pub fn draw_vertices(count: usize) {
    unsafe { sys::draw_arrays(sys::TRIANGLES, 0, count as i32) };
}

/// Draws triangles with every index in `indices`, using the bound program and attributes.
pub fn draw(indices: &Buffer) {
    indices.bind();
    unsafe { sys::draw_elements(sys::TRIANGLES, indices.len as i32, sys::UNSIGNED_SHORT, 0) };
}
