//! OpenGL ES 2.0 entry points, loaded through RetroArch's `get_proc_address`.

use std::ffi::{CStr, c_char, c_void};

use crate::libretro::HwGetProcAddressFn;

pub const COLOR_BUFFER_BIT: u32 = 0x4000;
pub const DEPTH_BUFFER_BIT: u32 = 0x0100;
pub const STENCIL_BUFFER_BIT: u32 = 0x0400;
pub const FRAMEBUFFER: u32 = 0x8D40;
pub const VERSION: u32 = 0x1F02;
pub const RENDERER: u32 = 0x1F01;
pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const COMPILE_STATUS: u32 = 0x8B81;
pub const LINK_STATUS: u32 = 0x8B82;
pub const MAX_VERTEX_ATTRIBS: u32 = 0x8869;
pub const BLEND: u32 = 0x0BE2;
pub const CULL_FACE: u32 = 0x0B44;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const SCISSOR_TEST: u32 = 0x0C11;
pub const STENCIL_TEST: u32 = 0x0B90;
pub const TEXTURE0: u32 = 0x84C0;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TRIANGLES: u32 = 0x0004;
pub const MAX_COMBINED_TEXTURE_IMAGE_UNITS: u32 = 0x8B4D;
pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;
pub const RENDERBUFFER: u32 = 0x8D41;
pub const ALPHA: u32 = 0x1906;
pub const RGB: u32 = 0x1907;
pub const RGBA: u32 = 0x1908;
pub const LUMINANCE: u32 = 0x1909;
pub const LUMINANCE_ALPHA: u32 = 0x190A;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const UNSIGNED_SHORT_4_4_4_4: u32 = 0x8033;
pub const UNSIGNED_SHORT_5_5_5_1: u32 = 0x8034;
pub const UNSIGNED_SHORT_5_6_5: u32 = 0x8363;
pub const LESS: u32 = 0x0201;
pub const ONE: u32 = 1;
pub const ZERO: u32 = 0;
pub const FUNC_ADD: u32 = 0x8006;

macro_rules! gl_api {
    ($($name:ident = $symbol:literal fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        pub struct Gl {
            $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        impl Gl {
            /// Loads every entry point, or names the first one the context lacks.
            pub fn load(get: HwGetProcAddressFn) -> Result<Gl, &'static str> {
                Ok(Gl {
                    $($name: unsafe {
                        let pointer = get(concat!($symbol, "\0").as_ptr().cast());
                        if pointer.is_null() {
                            return Err($symbol);
                        }
                        std::mem::transmute::<*const std::ffi::c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(pointer)
                    },)*
                })
            }
        }
    };
}

gl_api! {
    bind_framebuffer = "glBindFramebuffer" fn(u32, u32);
    viewport = "glViewport" fn(i32, i32, i32, i32);
    clear_color = "glClearColor" fn(f32, f32, f32, f32);
    clear = "glClear" fn(u32);
    get_string = "glGetString" fn(u32) -> *const c_char;
    get_integerv = "glGetIntegerv" fn(u32, *mut i32);
    enable = "glEnable" fn(u32);
    disable = "glDisable" fn(u32);
    depth_mask = "glDepthMask" fn(u8);
    color_mask = "glColorMask" fn(u8, u8, u8, u8);
    gen_buffers = "glGenBuffers" fn(i32, *mut u32);
    bind_buffer = "glBindBuffer" fn(u32, u32);
    buffer_data = "glBufferData" fn(u32, isize, *const c_void, u32);
    delete_buffers = "glDeleteBuffers" fn(i32, *const u32);
    create_shader = "glCreateShader" fn(u32) -> u32;
    shader_source = "glShaderSource" fn(u32, i32, *const *const c_char, *const i32);
    compile_shader = "glCompileShader" fn(u32);
    get_shaderiv = "glGetShaderiv" fn(u32, u32, *mut i32);
    get_shader_info_log = "glGetShaderInfoLog" fn(u32, i32, *mut i32, *mut c_char);
    delete_shader = "glDeleteShader" fn(u32);
    create_program = "glCreateProgram" fn() -> u32;
    attach_shader = "glAttachShader" fn(u32, u32);
    link_program = "glLinkProgram" fn(u32);
    get_programiv = "glGetProgramiv" fn(u32, u32, *mut i32);
    get_program_info_log = "glGetProgramInfoLog" fn(u32, i32, *mut i32, *mut c_char);
    use_program = "glUseProgram" fn(u32);
    delete_program = "glDeleteProgram" fn(u32);
    get_attrib_location = "glGetAttribLocation" fn(u32, *const c_char) -> i32;
    get_uniform_location = "glGetUniformLocation" fn(u32, *const c_char) -> i32;
    enable_vertex_attrib_array = "glEnableVertexAttribArray" fn(u32);
    disable_vertex_attrib_array = "glDisableVertexAttribArray" fn(u32);
    vertex_attrib_pointer = "glVertexAttribPointer" fn(u32, i32, u32, u8, i32, *const c_void);
    uniform1f = "glUniform1f" fn(i32, f32);
    uniform3f = "glUniform3f" fn(i32, f32, f32, f32);
    uniform4f = "glUniform4f" fn(i32, f32, f32, f32, f32);
    uniform_matrix4fv = "glUniformMatrix4fv" fn(i32, i32, u8, *const f32);
    draw_arrays = "glDrawArrays" fn(u32, i32, i32);
    draw_elements = "glDrawElements" fn(u32, i32, u32, *const c_void);
    active_texture = "glActiveTexture" fn(u32);
    bind_texture = "glBindTexture" fn(u32, u32);
    gen_textures = "glGenTextures" fn(i32, *mut u32);
    delete_textures = "glDeleteTextures" fn(i32, *const u32);
    pixel_storei = "glPixelStorei" fn(u32, i32);
    tex_image_2d = "glTexImage2D" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    tex_parameteri = "glTexParameteri" fn(u32, u32, i32);
    buffer_sub_data = "glBufferSubData" fn(u32, isize, isize, *const c_void);
    uniform1fv = "glUniform1fv" fn(i32, i32, *const f32);
    uniform2fv = "glUniform2fv" fn(i32, i32, *const f32);
    uniform3fv = "glUniform3fv" fn(i32, i32, *const f32);
    uniform4fv = "glUniform4fv" fn(i32, i32, *const f32);
    uniform1iv = "glUniform1iv" fn(i32, i32, *const i32);
    uniform2iv = "glUniform2iv" fn(i32, i32, *const i32);
    uniform3iv = "glUniform3iv" fn(i32, i32, *const i32);
    uniform4iv = "glUniform4iv" fn(i32, i32, *const i32);
    vertex_attrib4f = "glVertexAttrib4f" fn(u32, f32, f32, f32, f32);
    depth_func = "glDepthFunc" fn(u32);
    blend_func = "glBlendFunc" fn(u32, u32);
    blend_equation = "glBlendEquation" fn(u32);
    gen_framebuffers = "glGenFramebuffers" fn(i32, *mut u32);
    delete_framebuffers = "glDeleteFramebuffers" fn(i32, *const u32);
    framebuffer_texture_2d = "glFramebufferTexture2D" fn(u32, u32, u32, u32, i32);
    check_framebuffer_status = "glCheckFramebufferStatus" fn(u32) -> u32;
    gen_renderbuffers = "glGenRenderbuffers" fn(i32, *mut u32);
    delete_renderbuffers = "glDeleteRenderbuffers" fn(i32, *const u32);
    bind_renderbuffer = "glBindRenderbuffer" fn(u32, u32);
    renderbuffer_storage = "glRenderbufferStorage" fn(u32, u32, i32, i32);
    framebuffer_renderbuffer = "glFramebufferRenderbuffer" fn(u32, u32, u32, u32);
}

impl Gl {
    pub fn string(&self, name: u32) -> String {
        let text = unsafe { (self.get_string)(name) };
        if text.is_null() {
            return String::from("unknown");
        }
        unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
    }
}
