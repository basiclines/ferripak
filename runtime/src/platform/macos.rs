use crate::gl::Gl;
use crate::libretro::{ENV_GET_HW_RENDER_INTERFACE, HW_CONTEXT_VULKAN, HwContextResetFn, HwRenderCallback};
use std::ffi::{CStr, c_char, c_void};

pub(crate) const CONTEXT_ERROR: &str = "RetroArch refused Vulkan; set Settings > Drivers > Video to vulkan and restart";

unsafe extern "C" {
    fn ferripak_vk_open(interface: *const c_void) -> bool;
    fn ferripak_vk_close();
    fn ferripak_vk_begin(width: u32, height: u32) -> bool;
    fn ferripak_vk_finish() -> bool;
    fn ferripak_vk_error() -> *const c_char;
    fn ferripak_vk_clear_error();
    fn ferripak_vk_proc(name: *const c_char) -> *const c_void;
}

pub(crate) fn graphics_context(reset: HwContextResetFn, destroy: HwContextResetFn) -> HwRenderCallback {
    HwRenderCallback {
        context_type: HW_CONTEXT_VULKAN,
        context_reset: Some(reset),
        get_current_framebuffer: None,
        get_proc_address: None,
        depth: true,
        stencil: false,
        bottom_left_origin: false,
        version_major: 1,
        version_minor: 0,
        cache_context: false,
        context_destroy: Some(destroy),
        debug_context: false,
    }
}

pub(crate) fn take_error() -> Option<String> {
    unsafe {
        let pointer = ferripak_vk_error();
        if pointer.is_null() {
            return None;
        }
        let message = CStr::from_ptr(pointer).to_string_lossy().into_owned();
        ferripak_vk_clear_error();
        Some(message)
    }
}

fn result(success: bool) -> Result<(), String> {
    match (success, take_error()) {
        (_, Some(error)) => Err(error),
        (true, None) => Ok(()),
        (false, None) => Err("Vulkan operation failed without a diagnostic".into()),
    }
}

pub(crate) fn initialize(_hw: HwRenderCallback) -> Result<Gl, String> {
    let mut interface: *const c_void = std::ptr::null();
    if !crate::environment(ENV_GET_HW_RENDER_INTERFACE, &mut interface) || interface.is_null() {
        return Err("The frontend did not supply the Vulkan hardware interface".into());
    }
    result(unsafe { ferripak_vk_open(interface) })?;
    Gl::load(ferripak_vk_proc).map_err(|symbol| format!("The Vulkan compatibility backend lacks {symbol}"))
}

pub(crate) fn begin(width: u32, height: u32) -> Result<(), String> {
    result(unsafe { ferripak_vk_begin(width, height) })
}
pub(crate) fn finish() -> Result<(), String> {
    result(unsafe { ferripak_vk_finish() })
}
pub(crate) fn close() {
    unsafe { ferripak_vk_close() };
}
