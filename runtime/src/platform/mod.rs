#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub(crate) use linux::{CONTEXT_ERROR, graphics_context};
#[cfg(target_os = "macos")]
pub(crate) use macos::*;

#[cfg(target_os = "linux")]
pub(crate) fn initialize(hw: crate::libretro::HwRenderCallback) -> Result<crate::gl::Gl, String> {
    let get = hw.get_proc_address.ok_or("RetroArch reset GL without get_proc_address")?;
    crate::gl::Gl::load(get).map_err(|symbol| format!("The GL context lacks {symbol}"))
}

#[cfg(target_os = "linux")]
pub(crate) fn begin(_width: u32, _height: u32) -> Result<(), String> { Ok(()) }
#[cfg(target_os = "linux")]
pub(crate) fn finish() -> Result<(), String> { Ok(()) }
#[cfg(target_os = "linux")]
pub(crate) fn close() {}
#[cfg(target_os = "linux")]
pub(crate) fn take_error() -> Option<String> { None }
