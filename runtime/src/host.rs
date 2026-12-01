//! The host API: functions games import from the legacy `rustro` module. WAMR checks each pointer and
//! length against the game's memory before these run. A host function that rejects its arguments
//! traps the game with a message, like an out-of-bounds read would.

use std::ffi::c_void;
use std::ptr;

use crate::gl;
use crate::gpu::Gpu;
use crate::wamr::{self, NativeSymbol, Runtime};

type ExecEnv = *mut c_void;

/// Clear bits a game may pass to `clear`, named as in WebGL.
const CLEAR_BITS: u32 = gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT;

/// Runs `call` on the GPU and traps the game if it fails. Does nothing until the context is ready.
fn gpu<T: Default>(env: ExecEnv, call: impl FnOnce(&mut Gpu) -> Result<T, String>) -> T {
    match crate::with_gpu(call) {
        Some(Ok(value)) => {
            if let Some(error) = crate::platform::take_error() {
                wamr::raise(env, &error);
                T::default()
            } else {
                value
            }
        }
        Some(Err(message)) => {
            wamr::raise(env, &message);
            T::default()
        }
        None => T::default(),
    }
}

/// The game's memory WAMR validated for a `*~` argument.
unsafe fn bytes<'a>(data: *const u8, length: u32) -> &'a [u8] {
    if data.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(data, length as usize) } }
}

unsafe extern "C" fn trace(_env: ExecEnv, text: *const u8, length: u32) {
    let text = unsafe { bytes(text, length) };
    crate::log(crate::libretro::LOG_INFO, &format!("game: {}", String::from_utf8_lossy(text)));
}

unsafe extern "C" fn input(_env: ExecEnv, port: i32) -> i32 {
    u32::try_from(port).map_or(0, |port| crate::buttons(port) as i32)
}

unsafe extern "C" fn analog(_env: ExecEnv, port: i32, index: i32, id: i32) -> i32 {
    match (u32::try_from(port), u32::try_from(index), u32::try_from(id)) {
        (Ok(port), Ok(index), Ok(id)) => crate::analog_value(port, index, id) as i32,
        _ => 0,
    }
}

unsafe extern "C" fn rumble(_env: ExecEnv, port: i32, strong: f32, weak: f32) {
    if let Ok(port) = u32::try_from(port) {
        crate::set_rumble(port, strong, weak);
    }
}

unsafe extern "C" fn option(
    _env: ExecEnv, key: *const u8, key_len: u32, out: *mut u8, out_len: u32,
) -> u32 {
    let key = unsafe { bytes(key, key_len) };
    let Ok(key_str) = std::str::from_utf8(key) else {
        return 0;
    };
    let Some(val) = crate::get_option(key_str) else {
        return 0;
    };
    copy_out(val.as_bytes(), out, out_len)
}

unsafe extern "C" fn screen_size(_env: ExecEnv) -> u32 {
    let (w, h) = crate::screen_dimensions();
    ((w & 0xFFFF) << 16) | (h & 0xFFFF)
}

unsafe extern "C" fn username(_env: ExecEnv, out: *mut u8, out_len: u32) -> u32 {
    let name = crate::player_username();
    copy_out(name.as_bytes(), out, out_len)
}

unsafe extern "C" fn language(_env: ExecEnv) -> i32 {
    crate::player_language() as i32
}

unsafe extern "C" fn set_input_label(
    _env: ExecEnv, port: i32, device: i32, index: i32, id: i32, text: *const u8, length: u32,
) {
    let text = unsafe { bytes(text, length) };
    if let (Ok(port), Ok(device), Ok(index), Ok(id), Ok(label)) = (
        u32::try_from(port),
        u32::try_from(device),
        u32::try_from(index),
        u32::try_from(id),
        std::str::from_utf8(text),
    ) {
        crate::register_input_label(port, device, index, id, label);
    }
}

unsafe extern "C" fn state_read(_env: ExecEnv, out: *mut u8, out_len: u32) -> u32 {
    let buf = crate::STATE_BUF.lock().unwrap();
    copy_out(&buf, out, out_len)
}

unsafe extern "C" fn state_write(env: ExecEnv, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    if data.len() > crate::game::MAX_STATE_CAPACITY {
        return wamr::raise(
            env,
            &format!("state_write got {} bytes, max is {}", data.len(), crate::game::MAX_STATE_CAPACITY),
        );
    }
    let mut buf = crate::STATE_BUF.lock().unwrap();
    buf.clear();
    buf.extend_from_slice(data);
}

fn copy_out(src: &[u8], dst: *mut u8, dst_len: u32) -> u32 {
    if dst.is_null() {
        return 0;
    }
    let count = src.len().min(dst_len as usize);
    if count > 0 {
        unsafe { ptr::copy_nonoverlapping(src.as_ptr(), dst, count) };
    }
    count as u32
}

/// Sends interleaved 16-bit stereo samples: `length` is in bytes, 4 per frame.
unsafe extern "C" fn audio(env: ExecEnv, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    if data.len() % 4 != 0 {
        return wamr::raise(env, &format!("audio needs whole stereo frames (4 bytes each), got {} bytes", data.len()));
    }
    let samples: Vec<i16> = data.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect();
    crate::play_audio(&samples);
}

/// Copies the start of the save RAM into the game and returns how many bytes it copied.
unsafe extern "C" fn save_read(_env: ExecEnv, data: *mut u8, length: u32) -> u32 {
    let save = crate::SAVE.lock().unwrap();
    let count = save.len().min(length as usize);
    if count > 0 {
        unsafe { ptr::copy_nonoverlapping(save.as_ptr(), data, count) };
    }
    count as u32
}

/// Overwrites the start of the save RAM.
unsafe extern "C" fn save_write(env: ExecEnv, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    let mut save = crate::SAVE.lock().unwrap();
    let size = save.len();
    match save.get_mut(..data.len()) {
        Some(start) => start.copy_from_slice(data),
        None => wamr::raise(env, &format!("save_write got {} bytes, but the save holds {size}", data.len())),
    }
}

unsafe extern "C" fn clear_color(env: ExecEnv, red: f32, green: f32, blue: f32, alpha: f32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.clear_color)(red, green, blue, alpha) }))
}

unsafe extern "C" fn clear(env: ExecEnv, mask: u32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.clear)(mask & CLEAR_BITS) }))
}

unsafe extern "C" fn create_buffer(env: ExecEnv) -> u32 {
    gpu(env, |gpu| Ok(gpu.create_buffer()))
}

unsafe extern "C" fn bind_buffer(env: ExecEnv, target: u32, buffer: u32) {
    gpu(env, |gpu| gpu.bind_buffer(target, buffer))
}

unsafe extern "C" fn buffer_data(env: ExecEnv, target: u32, data: *const u8, length: u32, usage: u32) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| gpu.buffer_data(target, data, usage))
}

unsafe extern "C" fn buffer_sub_data(env: ExecEnv, target: u32, offset: u32, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| gpu.buffer_sub_data(target, offset, data))
}

unsafe extern "C" fn create_texture(env: ExecEnv) -> u32 {
    gpu(env, |gpu| Ok(gpu.create_texture()))
}

unsafe extern "C" fn active_texture(env: ExecEnv, unit: u32) {
    gpu(env, |gpu| gpu.active_texture(unit))
}

unsafe extern "C" fn bind_texture(env: ExecEnv, target: u32, texture: u32) {
    gpu(env, |gpu| gpu.bind_texture(target, texture))
}

/// Fills the bound texture with tightly packed pixels, or leaves them undefined for no data.
unsafe extern "C" fn tex_image_2d(
    env: ExecEnv, target: u32, level: i32, format: u32, width: i32, height: i32, kind: u32, data: *const u8,
    length: u32,
) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| gpu.tex_image_2d(target, level, format, width, height, kind, data))
}

unsafe extern "C" fn tex_parameteri(env: ExecEnv, target: u32, name: u32, value: i32) {
    gpu(env, |gpu| gpu.tex_parameteri(target, name, value))
}

unsafe extern "C" fn create_framebuffer(env: ExecEnv) -> u32 {
    gpu(env, |gpu| Ok(gpu.create_framebuffer()))
}

/// Framebuffer 0 is the screen: RetroArch's framebuffer for this frame.
unsafe extern "C" fn bind_framebuffer(env: ExecEnv, target: u32, framebuffer: u32) {
    gpu(env, |gpu| gpu.bind_framebuffer(target, framebuffer))
}

unsafe extern "C" fn framebuffer_texture_2d(
    env: ExecEnv, target: u32, attachment: u32, texture_target: u32, texture: u32, level: i32,
) {
    gpu(env, |gpu| gpu.framebuffer_texture_2d(target, attachment, texture_target, texture, level))
}

unsafe extern "C" fn create_renderbuffer(env: ExecEnv) -> u32 {
    gpu(env, |gpu| Ok(gpu.create_renderbuffer()))
}

unsafe extern "C" fn bind_renderbuffer(env: ExecEnv, target: u32, renderbuffer: u32) {
    gpu(env, |gpu| gpu.bind_renderbuffer(target, renderbuffer))
}

unsafe extern "C" fn renderbuffer_storage(env: ExecEnv, target: u32, format: u32, width: i32, height: i32) {
    gpu(env, |gpu| gpu.renderbuffer_storage(target, format, width, height))
}

unsafe extern "C" fn framebuffer_renderbuffer(
    env: ExecEnv, target: u32, attachment: u32, renderbuffer_target: u32, renderbuffer: u32,
) {
    gpu(env, |gpu| gpu.framebuffer_renderbuffer(target, attachment, renderbuffer_target, renderbuffer))
}

unsafe extern "C" fn check_framebuffer_status(env: ExecEnv, target: u32) -> u32 {
    gpu(env, |gpu| gpu.check_framebuffer_status(target))
}

unsafe extern "C" fn create_shader(env: ExecEnv, kind: u32, source: *const u8, length: u32) -> u32 {
    let source = unsafe { bytes(source, length) };
    gpu(env, |gpu| gpu.create_shader(kind, source))
}

unsafe extern "C" fn create_program(env: ExecEnv, vertex: u32, fragment: u32) -> u32 {
    gpu(env, |gpu| gpu.create_program(vertex, fragment))
}

unsafe extern "C" fn use_program(env: ExecEnv, program: u32) {
    gpu(env, |gpu| gpu.use_program(program))
}

unsafe extern "C" fn attrib_location(env: ExecEnv, program: u32, name: *const u8, length: u32) -> i32 {
    let name = unsafe { bytes(name, length) };
    gpu(env, |gpu| gpu.attrib_location(program, name))
}

unsafe extern "C" fn uniform_location(env: ExecEnv, program: u32, name: *const u8, length: u32) -> i32 {
    let name = unsafe { bytes(name, length) };
    gpu(env, |gpu| gpu.uniform_location(program, name))
}

unsafe extern "C" fn vertex_attrib_pointer(
    env: ExecEnv, index: u32, size: i32, kind: u32, normalized: u32, stride: i32, offset: u32,
) {
    gpu(env, |gpu| gpu.vertex_attrib_pointer(index, size, kind, normalized != 0, stride, offset))
}

unsafe extern "C" fn disable_vertex_attrib_array(env: ExecEnv, index: u32) {
    gpu(env, |gpu| gpu.disable_vertex_attrib_array(index))
}

unsafe extern "C" fn vertex_attrib4f(env: ExecEnv, index: u32, x: f32, y: f32, z: f32, w: f32) {
    gpu(env, |gpu| gpu.vertex_attrib4f(index, [x, y, z, w]))
}

unsafe extern "C" fn uniform1f(env: ExecEnv, location: i32, x: f32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.uniform1f)(location, x) }))
}

unsafe extern "C" fn uniform3f(env: ExecEnv, location: i32, x: f32, y: f32, z: f32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.uniform3f)(location, x, y, z) }))
}

unsafe extern "C" fn uniform4f(env: ExecEnv, location: i32, x: f32, y: f32, z: f32, w: f32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.uniform4f)(location, x, y, z, w) }))
}

/// Sets one or more column-major 4x4 matrices: `length` is in bytes, 64 per matrix.
unsafe extern "C" fn uniform_matrix4fv(env: ExecEnv, location: i32, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| {
        if data.is_empty() || data.len() % 64 != 0 {
            return Err(format!("uniform_matrix4fv needs 64 bytes per matrix, got {}", data.len()));
        }
        unsafe { (gpu.gl.uniform_matrix4fv)(location, (data.len() / 64) as i32, 0, data.as_ptr().cast()) };
        Ok(())
    })
}

/// Sets a uniform or uniform array from floats, `components` (1 to 4) per value, 4 bytes each.
unsafe extern "C" fn uniformfv(env: ExecEnv, location: i32, components: u32, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| gpu.uniformfv(location, components, data))
}

/// Like `uniformfv` with 32-bit integers.
unsafe extern "C" fn uniformiv(env: ExecEnv, location: i32, components: u32, data: *const u8, length: u32) {
    let data = unsafe { bytes(data, length) };
    gpu(env, |gpu| gpu.uniformiv(location, components, data))
}

unsafe extern "C" fn viewport(env: ExecEnv, x: i32, y: i32, width: i32, height: i32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.viewport)(x, y, width, height) }))
}

unsafe extern "C" fn depth_mask(env: ExecEnv, on: u32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.depth_mask)((on != 0) as u8) }))
}

unsafe extern "C" fn depth_func(env: ExecEnv, function: u32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.depth_func)(function) }))
}

unsafe extern "C" fn blend_func(env: ExecEnv, source: u32, destination: u32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.blend_func)(source, destination) }))
}

unsafe extern "C" fn blend_equation(env: ExecEnv, mode: u32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.blend_equation)(mode) }))
}

unsafe extern "C" fn enable(env: ExecEnv, capability: u32) {
    gpu(env, |gpu| gpu.set_capability(capability, true))
}

unsafe extern "C" fn disable(env: ExecEnv, capability: u32) {
    gpu(env, |gpu| gpu.set_capability(capability, false))
}

unsafe extern "C" fn draw_arrays(env: ExecEnv, mode: u32, first: i32, count: i32) {
    gpu(env, |gpu| Ok(unsafe { (gpu.gl.draw_arrays)(mode, first, count) }))
}

unsafe extern "C" fn draw_elements(env: ExecEnv, mode: u32, count: i32, kind: u32, offset: u32) {
    gpu(env, |gpu| gpu.draw_elements(mode, count, kind, offset))
}

const fn native(symbol: &'static std::ffi::CStr, function: *const c_void, signature: &'static std::ffi::CStr) -> NativeSymbol {
    NativeSymbol { symbol: symbol.as_ptr(), function, signature: signature.as_ptr(), attachment: ptr::null_mut() }
}

/// Signatures use WAMR's notation: `i` i32, `f` f32, `*~` a pointer and its length in bytes.
static mut NATIVES: [NativeSymbol; 56] = [
    native(c"trace", trace as *const c_void, c"(*~)"),
    native(c"input", input as *const c_void, c"(i)i"),
    native(c"analog", analog as *const c_void, c"(iii)i"),
    native(c"rumble", rumble as *const c_void, c"(iff)"),
    native(c"option", option as *const c_void, c"(*~*~)i"),
    native(c"screen_size", screen_size as *const c_void, c"()i"),
    native(c"username", username as *const c_void, c"(*~)i"),
    native(c"language", language as *const c_void, c"()i"),
    native(c"set_input_label", set_input_label as *const c_void, c"(iiii*~)"),
    native(c"state_read", state_read as *const c_void, c"(*~)i"),
    native(c"state_write", state_write as *const c_void, c"(*~)"),
    native(c"audio", audio as *const c_void, c"(*~)"),
    native(c"save_read", save_read as *const c_void, c"(*~)i"),
    native(c"save_write", save_write as *const c_void, c"(*~)"),
    native(c"clear_color", clear_color as *const c_void, c"(ffff)"),
    native(c"clear", clear as *const c_void, c"(i)"),
    native(c"create_buffer", create_buffer as *const c_void, c"()i"),
    native(c"bind_buffer", bind_buffer as *const c_void, c"(ii)"),
    native(c"buffer_data", buffer_data as *const c_void, c"(i*~i)"),
    native(c"create_shader", create_shader as *const c_void, c"(i*~)i"),
    native(c"create_program", create_program as *const c_void, c"(ii)i"),
    native(c"use_program", use_program as *const c_void, c"(i)"),
    native(c"attrib_location", attrib_location as *const c_void, c"(i*~)i"),
    native(c"uniform_location", uniform_location as *const c_void, c"(i*~)i"),
    native(c"vertex_attrib_pointer", vertex_attrib_pointer as *const c_void, c"(iiiiii)"),
    native(c"disable_vertex_attrib_array", disable_vertex_attrib_array as *const c_void, c"(i)"),
    native(c"uniform1f", uniform1f as *const c_void, c"(if)"),
    native(c"uniform3f", uniform3f as *const c_void, c"(ifff)"),
    native(c"uniform4f", uniform4f as *const c_void, c"(iffff)"),
    native(c"uniform_matrix4fv", uniform_matrix4fv as *const c_void, c"(i*~)"),
    native(c"enable", enable as *const c_void, c"(i)"),
    native(c"disable", disable as *const c_void, c"(i)"),
    native(c"draw_arrays", draw_arrays as *const c_void, c"(iii)"),
    native(c"draw_elements", draw_elements as *const c_void, c"(iiii)"),
    native(c"buffer_sub_data", buffer_sub_data as *const c_void, c"(ii*~)"),
    native(c"create_texture", create_texture as *const c_void, c"()i"),
    native(c"active_texture", active_texture as *const c_void, c"(i)"),
    native(c"bind_texture", bind_texture as *const c_void, c"(ii)"),
    native(c"tex_image_2d", tex_image_2d as *const c_void, c"(iiiiii*~)"),
    native(c"tex_parameteri", tex_parameteri as *const c_void, c"(iii)"),
    native(c"create_framebuffer", create_framebuffer as *const c_void, c"()i"),
    native(c"bind_framebuffer", bind_framebuffer as *const c_void, c"(ii)"),
    native(c"framebuffer_texture_2d", framebuffer_texture_2d as *const c_void, c"(iiiii)"),
    native(c"create_renderbuffer", create_renderbuffer as *const c_void, c"()i"),
    native(c"bind_renderbuffer", bind_renderbuffer as *const c_void, c"(ii)"),
    native(c"renderbuffer_storage", renderbuffer_storage as *const c_void, c"(iiii)"),
    native(c"framebuffer_renderbuffer", framebuffer_renderbuffer as *const c_void, c"(iiii)"),
    native(c"check_framebuffer_status", check_framebuffer_status as *const c_void, c"(i)i"),
    native(c"vertex_attrib4f", vertex_attrib4f as *const c_void, c"(iffff)"),
    native(c"uniformfv", uniformfv as *const c_void, c"(ii*~)"),
    native(c"uniformiv", uniformiv as *const c_void, c"(ii*~)"),
    native(c"viewport", viewport as *const c_void, c"(iiii)"),
    native(c"depth_mask", depth_mask as *const c_void, c"(i)"),
    native(c"depth_func", depth_func as *const c_void, c"(i)"),
    native(c"blend_func", blend_func as *const c_void, c"(ii)"),
    native(c"blend_equation", blend_equation as *const c_void, c"(i)"),
];

/// Starts WAMR with the host API registered. Each start registers again, because stopping WAMR
/// forgets every registration.
pub fn start_runtime() -> Result<Runtime, String> {
    let natives = &raw mut NATIVES;
    Runtime::start(c"rustro", natives.cast(), unsafe { (*natives).len() })
}
