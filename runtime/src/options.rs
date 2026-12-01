//! RetroArch Quick Menu Core Options (V2 with legacy V1 fallback), live updates and parsing.

use std::ffi::{CStr, CString, c_uint};
use std::ptr;

use crate::libretro::*;

pub const DEFAULT_WIDTH: u32 = 640;
pub const DEFAULT_HEIGHT: u32 = 360;

// Keep serialized option keys so existing frontend settings and cartridges remain valid.
pub const KEY_QUALITY: &CStr = c"rustro_quality";
pub const KEY_RESOLUTION: &CStr = c"rustro_resolution";
pub const KEY_CAMERA: &CStr = c"rustro_camera";
pub const KEY_RUMBLE: &CStr = c"rustro_rumble";

const EMPTY_VALUE: CoreOptionValue = CoreOptionValue { value: ptr::null(), label: ptr::null() };

const fn values<const N: usize>(items: [(&'static CStr, &'static CStr); N]) -> [CoreOptionValue; NUM_CORE_OPTION_VALUES_MAX] {
    let mut out = [EMPTY_VALUE; NUM_CORE_OPTION_VALUES_MAX];
    let mut i = 0;
    while i < N {
        out[i] = CoreOptionValue { value: items[i].0.as_ptr(), label: items[i].1.as_ptr() };
        i += 1;
    }
    out
}

const CATEGORIES: [CoreOptionV2Category; 3] = [
    CoreOptionV2Category {
        key: c"video".as_ptr(),
        desc: c"Video".as_ptr(),
        info: c"Graphics quality, internal rendering resolution and camera framing.".as_ptr(),
    },
    CoreOptionV2Category {
        key: c"input".as_ptr(),
        desc: c"Input".as_ptr(),
        info: c"Controller feedback and haptic rumble settings.".as_ptr(),
    },
    CoreOptionV2Category { key: ptr::null(), desc: ptr::null(), info: ptr::null() },
];

const DEFINITIONS: [CoreOptionV2Definition; 5] = [
    CoreOptionV2Definition {
        key: KEY_QUALITY.as_ptr(),
        desc: c"Graphics Quality".as_ptr(),
        desc_categorized: c"Graphics Quality".as_ptr(),
        info: c"Visual effects preset (bloom, reflections, energy fences). Game Default keeps each game's tuned preset.".as_ptr(),
        info_categorized: c"Visual effects preset (bloom, reflections, energy fences). Game Default keeps each game's tuned preset.".as_ptr(),
        category_key: c"video".as_ptr(),
        values: values([
            (c"auto", c"Game Default"),
            (c"low", c"Low (Fastest)"),
            (c"medium", c"Medium (Balanced)"),
            (c"high", c"High"),
            (c"ultra", c"Ultra (Desktop)"),
        ]),
        default_value: c"auto".as_ptr(),
    },
    CoreOptionV2Definition {
        key: KEY_RESOLUTION.as_ptr(),
        desc: c"Internal Resolution".as_ptr(),
        desc_categorized: c"Internal Resolution".as_ptr(),
        info: c"Actual 3D rendering resolution, not window size. Desktop resolutions are demanding; 360p remains the Raspberry Pi 3 default.".as_ptr(),
        info_categorized: c"Actual 3D rendering resolution, not window size. Desktop resolutions are demanding; 360p remains the Raspberry Pi 3 default.".as_ptr(),
        category_key: c"video".as_ptr(),
        values: values([
            (c"640x360", c"640x360 (360p - Default)"),
            (c"960x540", c"960x540 (540p - Sharp)"),
            (c"1280x720", c"1280x720 (720p - HD)"),
            (c"1920x1080", c"1920x1080 (1080p - Desktop)"),
            (c"2560x1440", c"2560x1440 (1440p - Desktop)"),
            (c"3840x2160", c"3840x2160 (4K - Desktop)"),
        ]),
        default_value: c"640x360".as_ptr(),
    },
    CoreOptionV2Definition {
        key: KEY_CAMERA.as_ptr(),
        desc: c"Camera View".as_ptr(),
        desc_categorized: c"Camera View".as_ptr(),
        info: c"Preferred camera framing for supported 3D games.".as_ptr(),
        info_categorized: c"Preferred camera framing for supported 3D games.".as_ptr(),
        category_key: c"video".as_ptr(),
        values: values([
            (c"auto", c"Game Default"),
            (c"chase", c"Chase"),
            (c"wide", c"Wide"),
        ]),
        default_value: c"auto".as_ptr(),
    },
    CoreOptionV2Definition {
        key: KEY_RUMBLE.as_ptr(),
        desc: c"Controller Rumble".as_ptr(),
        desc_categorized: c"Controller Rumble".as_ptr(),
        info: c"Enable vibration feedback for collisions, boosts and explosions.".as_ptr(),
        info_categorized: c"Enable vibration feedback for collisions, boosts and explosions.".as_ptr(),
        category_key: c"input".as_ptr(),
        values: values([
            (c"on", c"Enabled"),
            (c"off", c"Disabled"),
        ]),
        default_value: c"on".as_ptr(),
    },
    CoreOptionV2Definition {
        key: ptr::null(),
        desc: ptr::null(),
        desc_categorized: ptr::null(),
        info: ptr::null(),
        info_categorized: ptr::null(),
        category_key: ptr::null(),
        values: [EMPTY_VALUE; NUM_CORE_OPTION_VALUES_MAX],
        default_value: ptr::null(),
    },
];

const LEGACY_VARIABLES: [Variable; 5] = [
    Variable { key: KEY_QUALITY.as_ptr(), value: c"Graphics Quality; auto|low|medium|high|ultra".as_ptr() },
    Variable { key: KEY_RESOLUTION.as_ptr(), value: c"Internal Resolution; 640x360|960x540|1280x720|1920x1080|2560x1440|3840x2160".as_ptr() },
    Variable { key: KEY_CAMERA.as_ptr(), value: c"Camera View; auto|chase|wide".as_ptr() },
    Variable { key: KEY_RUMBLE.as_ptr(), value: c"Controller Rumble; on|off".as_ptr() },
    Variable { key: ptr::null(), value: ptr::null() },
];

pub struct CoreOptions {
    pub quality: String,
    pub resolution: String,
    pub camera: String,
    pub rumble: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for CoreOptions {
    fn default() -> Self {
        Self {
            quality: "auto".into(),
            resolution: "640x360".into(),
            camera: "auto".into(),
            rumble: true,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        }
    }
}

/// Registers Core Options with RetroArch, preferring V2 categories and falling back to legacy variables.
pub fn register(env: impl Fn(c_uint, *mut std::ffi::c_void) -> bool) {
    let mut version: c_uint = 0;
    if env(ENV_GET_CORE_OPTIONS_VERSION, (&raw mut version).cast()) && version >= 2 {
        let mut v2 = CoreOptionsV2 {
            categories: CATEGORIES.as_ptr(),
            definitions: DEFINITIONS.as_ptr(),
        };
        env(ENV_SET_CORE_OPTIONS_V2, (&raw mut v2).cast());
    } else {
        let mut legacy = LEGACY_VARIABLES;
        env(ENV_SET_VARIABLES, legacy.as_mut_ptr().cast());
    }
}

pub fn parse_resolution(value: &str) -> (u32, u32) {
    match value {
        "640x360" => (640, 360),
        "960x540" => (960, 540),
        "1280x720" => (1280, 720),
        "1920x1080" => (1920, 1080),
        "2560x1440" => (2560, 1440),
        "3840x2160" => (3840, 2160),
        _ => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
    }
}

fn read_var(env: &impl Fn(c_uint, *mut std::ffi::c_void) -> bool, key: &CStr) -> Option<String> {
    let mut var = Variable { key: key.as_ptr(), value: ptr::null() };
    if env(ENV_GET_VARIABLE, (&raw mut var).cast()) && !var.value.is_null() {
        Some(unsafe { CStr::from_ptr(var.value) }.to_string_lossy().into_owned())
    } else {
        None
    }
}

impl CoreOptions {
    /// Reads all core options from the frontend. Returns `true` when the internal resolution changed.
    pub fn refresh(&mut self, env: impl Fn(c_uint, *mut std::ffi::c_void) -> bool) -> bool {
        self.quality = read_var(&env, KEY_QUALITY).unwrap_or_else(|| "auto".into());
        self.resolution = read_var(&env, KEY_RESOLUTION).unwrap_or_else(|| "640x360".into());
        self.camera = read_var(&env, KEY_CAMERA).unwrap_or_else(|| "auto".into());
        self.rumble = read_var(&env, KEY_RUMBLE).as_deref() != Some("off");
        let (width, height) = parse_resolution(&self.resolution);
        let resized = width != self.width || height != self.height;
        self.width = width;
        self.height = height;
        resized
    }

    /// Looks up a known core option, or queries the frontend directly for custom keys.
    pub fn get(&self, key: &str, env: impl Fn(c_uint, *mut std::ffi::c_void) -> bool) -> Option<String> {
        match key {
            "rustro_quality" => Some(self.quality.clone()),
            "rustro_resolution" => Some(self.resolution.clone()),
            "rustro_camera" => Some(self.camera.clone()),
            "rustro_rumble" => Some(if self.rumble { "on".into() } else { "off".into() }),
            _ => CString::new(key).ok().and_then(|c| read_var(&env, &c)),
        }
    }
}
