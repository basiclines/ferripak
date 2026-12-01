use crate::libretro::{HW_CONTEXT_OPENGLES2, HwContextResetFn, HwRenderCallback};

pub(crate) const CONTEXT_ERROR: &str =
    "RetroArch refused an OpenGL ES 2.0 context; set Settings > Drivers > Video to gl";

pub(crate) fn graphics_context(reset: HwContextResetFn, destroy: HwContextResetFn) -> HwRenderCallback {
    HwRenderCallback {
        context_type: HW_CONTEXT_OPENGLES2,
        context_reset: Some(reset),
        get_current_framebuffer: None,
        get_proc_address: None,
        depth: true,
        stencil: false,
        bottom_left_origin: true,
        version_major: 2,
        version_minor: 0,
        cache_context: false,
        context_destroy: Some(destroy),
        debug_context: false,
    }
}
