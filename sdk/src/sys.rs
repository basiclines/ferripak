//! Ferripak Core's raw host API. The legacy `rustro` module name preserves cartridge compatibility.
//! Lengths are in bytes.
//! The safe wrappers in the rest of the SDK are usually easier.

#[link(wasm_import_module = "rustro")]
unsafe extern "C" {
    /// Writes text to RetroArch's log.
    pub fn trace(text: *const u8, length: usize);
    /// The RetroPad buttons held on `port`, one bit per libretro button id.
    pub fn input(port: i32) -> i32;
    /// Reads an analog stick axis or trigger button (`-32768..=32767`).
    pub fn analog(port: i32, index: i32, id: i32) -> i32;
    /// Sets controller rumble strength (`0.0..=1.0`) for strong and weak motors.
    pub fn rumble(port: i32, strong: f32, weak: f32);
    /// Copies the current UTF-8 value of Core Option `key` into `out`, returning bytes copied.
    pub fn option(key: *const u8, key_len: usize, out: *mut u8, out_len: usize) -> usize;
    /// Current screen size packed as `(width << 16) | height`.
    pub fn screen_size() -> u32;
    /// Copies the player's RetroArch nickname into `out`, returning bytes copied.
    pub fn username(out: *mut u8, out_len: usize) -> usize;
    /// RetroArch's configured `retro_language` enum ID (`0` = English).
    pub fn language() -> i32;
    /// Registers a friendly RetroArch Controls menu label for a button or analog axis.
    pub fn set_input_label(port: i32, device: i32, index: i32, id: i32, text: *const u8, length: usize);
    /// Reads the staged save-state payload during `state_load`, returning bytes copied.
    pub fn state_read(out: *mut u8, out_len: usize) -> usize;
    /// Writes the serialized save-state payload during `state_save`.
    pub fn state_write(data: *const u8, length: usize);
    /// Plays interleaved 16-bit stereo samples at 48 kHz. 4 bytes per frame, or the game stops.
    pub fn audio(samples: *const i16, length: usize);
    /// Copies the start of the 4096-byte save RAM into `data` and returns how many bytes it copied.
    pub fn save_read(data: *mut u8, length: usize) -> usize;
    /// Overwrites the start of the save RAM. Writing past its end stops the game.
    pub fn save_write(data: *const u8, length: usize);

    pub fn clear_color(red: f32, green: f32, blue: f32, alpha: f32);
    pub fn clear(mask: u32);
    pub fn create_buffer() -> u32;
    pub fn bind_buffer(target: u32, buffer: u32);
    pub fn buffer_data(target: u32, data: *const u8, length: usize, usage: u32);
    pub fn create_shader(kind: u32, source: *const u8, length: usize) -> u32;
    pub fn create_program(vertex: u32, fragment: u32) -> u32;
    pub fn use_program(program: u32);
    pub fn attrib_location(program: u32, name: *const u8, length: usize) -> i32;
    pub fn uniform_location(program: u32, name: *const u8, length: usize) -> i32;
    /// Reads from the bound ARRAY_BUFFER, `offset` bytes in, and turns the attribute on.
    pub fn vertex_attrib_pointer(index: u32, size: i32, kind: u32, normalized: u32, stride: i32, offset: u32);
    pub fn disable_vertex_attrib_array(index: u32);
    pub fn uniform1f(location: i32, x: f32);
    pub fn uniform3f(location: i32, x: f32, y: f32, z: f32);
    pub fn uniform4f(location: i32, x: f32, y: f32, z: f32, w: f32);
    /// Column-major 4x4 matrices, 64 bytes each.
    pub fn uniform_matrix4fv(location: i32, data: *const f32, length: usize);
    /// Only BLEND, CULL_FACE and DEPTH_TEST. Every frame starts with all three off.
    pub fn enable(capability: u32);
    pub fn disable(capability: u32);
    pub fn draw_arrays(mode: u32, first: i32, count: i32);
    /// Reads indices from the bound ELEMENT_ARRAY_BUFFER, `offset` bytes in.
    pub fn draw_elements(mode: u32, count: i32, kind: u32, offset: u32);

    /// Overwrites part of the bound buffer, `offset` bytes in.
    pub fn buffer_sub_data(target: u32, offset: u32, data: *const u8, length: usize);
    /// Sets the value a turned-off attribute reads in every vertex.
    pub fn vertex_attrib4f(index: u32, x: f32, y: f32, z: f32, w: f32);
    /// Sets a uniform or uniform array, `components` (1 to 4) 4-byte numbers per value.
    pub fn uniformfv(location: i32, components: u32, data: *const f32, length: usize);
    pub fn uniformiv(location: i32, components: u32, data: *const i32, length: usize);

    pub fn create_texture() -> u32;
    /// `TEXTURE0 + n`, picking the unit `bind_texture` binds to.
    pub fn active_texture(unit: u32);
    /// Only TEXTURE_2D. Every frame starts with no textures bound and TEXTURE0 active.
    pub fn bind_texture(target: u32, texture: u32);
    /// Fills the bound texture. `format` is also the internal format. `data` holds exactly
    /// `width * height` tightly packed pixels, or is empty to leave them undefined.
    pub fn tex_image_2d(
        target: u32, level: i32, format: u32, width: i32, height: i32, kind: u32, data: *const u8, length: usize,
    );
    pub fn tex_parameteri(target: u32, name: u32, value: i32);

    pub fn create_framebuffer() -> u32;
    /// Framebuffer 0 is the screen. Every frame starts with it bound.
    pub fn bind_framebuffer(target: u32, framebuffer: u32);
    /// Attaches to the bound framebuffer, which can't be the screen.
    pub fn framebuffer_texture_2d(target: u32, attachment: u32, texture_target: u32, texture: u32, level: i32);
    pub fn create_renderbuffer() -> u32;
    pub fn bind_renderbuffer(target: u32, renderbuffer: u32);
    pub fn renderbuffer_storage(target: u32, format: u32, width: i32, height: i32);
    pub fn framebuffer_renderbuffer(target: u32, attachment: u32, renderbuffer_target: u32, renderbuffer: u32);
    pub fn check_framebuffer_status(target: u32) -> u32;

    /// Every frame starts with the full 640 x 360 viewport.
    pub fn viewport(x: i32, y: i32, width: i32, height: i32);
    /// Depth writes, depth test LESS, blending ONE ZERO with FUNC_ADD at the start of every frame.
    pub fn depth_mask(on: u32);
    pub fn depth_func(function: u32);
    pub fn blend_func(source: u32, destination: u32);
    pub fn blend_equation(mode: u32);
}

pub const COLOR_BUFFER_BIT: u32 = 0x4000;
pub const DEPTH_BUFFER_BIT: u32 = 0x0100;
pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const STATIC_DRAW: u32 = 0x88E4;
pub const DYNAMIC_DRAW: u32 = 0x88E8;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const FLOAT: u32 = 0x1406;
pub const UNSIGNED_SHORT: u32 = 0x1403;
pub const TRIANGLES: u32 = 0x0004;
pub const CULL_FACE: u32 = 0x0B44;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const BLEND: u32 = 0x0BE2;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE0: u32 = 0x84C0;
pub const TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const TEXTURE_WRAP_S: u32 = 0x2802;
pub const TEXTURE_WRAP_T: u32 = 0x2803;
pub const NEAREST: i32 = 0x2600;
pub const LINEAR: i32 = 0x2601;
pub const CLAMP_TO_EDGE: i32 = 0x812F;
pub const RGBA: u32 = 0x1908;
pub const RGB: u32 = 0x1907;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const FRAMEBUFFER: u32 = 0x8D40;
pub const RENDERBUFFER: u32 = 0x8D41;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const DEPTH_ATTACHMENT: u32 = 0x8D00;
pub const DEPTH_COMPONENT16: u32 = 0x81A5;
pub const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
pub const SRC_ALPHA: u32 = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const ONE: u32 = 1;
pub const FUNC_ADD: u32 = 0x8006;

pub const DEVICE_JOYPAD: u32 = 1;
pub const DEVICE_ANALOG: u32 = 5;
pub const ANALOG_LEFT: u32 = 0;
pub const ANALOG_RIGHT: u32 = 1;
pub const ANALOG_BUTTON: u32 = 2;
pub const ANALOG_X: u32 = 0;
pub const ANALOG_Y: u32 = 1;
