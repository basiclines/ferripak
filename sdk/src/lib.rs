//! Ferripak SDK: write portable game cartridges for Ferripak Core.
//!
//! A game is a type that implements [`Game`], registered with [`game!`]:
//!
//! ```ignore
//! struct Spinner { angle: f32 }
//! impl ferripak::Game for Spinner {
//!     fn start() -> Self { Spinner { angle: 0.0 } }
//!     fn update(&mut self) { self.angle += 0.01; }
//! }
//! ferripak::game!(Spinner);
//! ```
//!
//! Build it with `cargo build --release --target wasm32-unknown-unknown` and `panic = "abort"`.

pub mod audio;
pub mod gpu;
pub mod math;
pub mod mesh;
pub mod save;
pub mod sys;

/// The host API version this SDK targets. The core refuses games built for another version.
pub const API_VERSION: u32 = 1;

pub trait Game {
    /// Fixed maximum serialized save-state byte length for RetroArch Save States & Rewind.
    /// Leave at `0` if this game does not implement save states.
    const STATE_CAPACITY: usize = 0;

    /// Runs once, on the first frame, after the GPU is ready.
    fn start() -> Self;

    /// Runs every frame, 60 times a second. Draw the whole frame here. Sounds started with
    /// [`audio::play`] are mixed and sent to RetroArch after it returns.
    fn update(&mut self);

    /// Handles RetroArch's Quick Menu "Restart" in place without rebuilding GPU resources.
    /// Returning `false` (default) lets the core perform a full clean restart automatically.
    fn reset(&mut self) -> bool {
        false
    }

    /// Serializes deterministic game state for RetroArch Save States, Rewind, and Netplay.
    fn save_state(&self) -> Option<Vec<u8>> {
        None
    }

    /// Restores deterministic game state previously created by [`Game::save_state`].
    fn load_state(&mut self, _data: &[u8]) -> bool {
        false
    }
}

/// Exports the functions the core calls: `rustro_api_version`, `start`, `update`, and optional
/// `reset` / `state_size` / `state_save` / `state_load` hooks.
#[macro_export]
macro_rules! game {
    ($game:ty) => {
        static mut FERRIPAK_GAME: Option<$game> = None;

        #[unsafe(export_name = "rustro_api_version")]
        pub extern "C" fn ferripak_api_version() -> u32 {
            $crate::API_VERSION
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn start() {
            $crate::trace_panics();
            let game = <$game as $crate::Game>::start();
            // The core calls one export at a time, so nothing else touches the game.
            unsafe { *(&raw mut FERRIPAK_GAME) = Some(game) };
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn update() {
            if let Some(game) = unsafe { (*(&raw mut FERRIPAK_GAME)).as_mut() } {
                $crate::Game::update(game);
            }
            $crate::audio::flush();
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn reset() -> u32 {
            match unsafe { (*(&raw mut FERRIPAK_GAME)).as_mut() } {
                Some(game) => u32::from($crate::Game::reset(game)),
                None => 0,
            }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn state_size() -> u32 {
            <$game as $crate::Game>::STATE_CAPACITY as u32
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn state_save() -> u32 {
            let cap = <$game as $crate::Game>::STATE_CAPACITY;
            if cap == 0 {
                return 0;
            }
            let Some(game) = (unsafe { (*(&raw mut FERRIPAK_GAME)).as_ref() }) else {
                return 0;
            };
            let Some(bytes) = $crate::Game::save_state(game) else {
                return 0;
            };
            if bytes.len() > cap {
                return 0;
            }
            unsafe { $crate::sys::state_write(bytes.as_ptr(), bytes.len()) };
            1
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn state_load() -> u32 {
            let cap = <$game as $crate::Game>::STATE_CAPACITY;
            if cap == 0 {
                return 0;
            }
            let Some(game) = (unsafe { (*(&raw mut FERRIPAK_GAME)).as_mut() }) else {
                return 0;
            };
            let mut buf = vec![0u8; cap];
            let len = unsafe { $crate::sys::state_read(buf.as_mut_ptr(), buf.len()) };
            buf.truncate(len);
            u32::from($crate::Game::load_state(game, &buf))
        }
    };
}

/// Sends panic messages to RetroArch's log before the game stops.
#[doc(hidden)]
pub fn trace_panics() {
    std::panic::set_hook(Box::new(|info| trace(&info.to_string())));
}

/// Writes a line to RetroArch's log.
pub fn trace(text: &str) {
    unsafe { sys::trace(text.as_ptr(), text.len()) };
}

/// The RetroPad buttons held on `port` (0 is player one). Test them with the [`button`] masks.
pub fn buttons(port: u32) -> u16 {
    unsafe { sys::input(port as i32) as u16 }
}

/// Normalizes a raw libretro analog reading (`-32768..=32767`) to `-1.0..=1.0`.
pub fn normalize_axis(raw: i32) -> f32 {
    (raw as f32 / 32767.0).clamp(-1.0, 1.0)
}

/// Applies a symmetric deadzone (`0.0..1.0`) and rescales the remaining range smoothly to `0.0..=1.0`.
pub fn apply_deadzone(value: f32, deadzone: f32) -> f32 {
    let dz = deadzone.clamp(0.0, 0.95);
    let mag = value.abs();
    if mag <= dz {
        0.0
    } else {
        ((mag - dz) / (1.0 - dz)).min(1.0).copysign(value)
    }
}

/// Left analog stick `(x, y)` on `port`, each normalized to `-1.0..=1.0` (`+x` right, `+y` down).
pub fn stick_left(port: u32) -> (f32, f32) {
    let x = unsafe { sys::analog(port as i32, sys::ANALOG_LEFT as i32, sys::ANALOG_X as i32) };
    let y = unsafe { sys::analog(port as i32, sys::ANALOG_LEFT as i32, sys::ANALOG_Y as i32) };
    (normalize_axis(x), normalize_axis(y))
}

/// Right analog stick `(x, y)` on `port`, each normalized to `-1.0..=1.0`.
pub fn stick_right(port: u32) -> (f32, f32) {
    let x = unsafe { sys::analog(port as i32, sys::ANALOG_RIGHT as i32, sys::ANALOG_X as i32) };
    let y = unsafe { sys::analog(port as i32, sys::ANALOG_RIGHT as i32, sys::ANALOG_Y as i32) };
    (normalize_axis(x), normalize_axis(y))
}

/// Left analog trigger (`L2`, `0.0..=1.0`), falling back to digital `L2` if analog isn't reported.
pub fn trigger_left(port: u32) -> f32 {
    let raw = unsafe { sys::analog(port as i32, sys::ANALOG_BUTTON as i32, 12) };
    let analog = (raw as f32 / 32767.0).clamp(0.0, 1.0);
    if analog > 0.01 {
        analog
    } else if buttons(port) & button::L2 != 0 {
        1.0
    } else {
        0.0
    }
}

/// Right analog trigger (`R2`, `0.0..=1.0`), falling back to digital `R2` if analog isn't reported.
pub fn trigger_right(port: u32) -> f32 {
    let raw = unsafe { sys::analog(port as i32, sys::ANALOG_BUTTON as i32, 13) };
    let analog = (raw as f32 / 32767.0).clamp(0.0, 1.0);
    if analog > 0.01 {
        analog
    } else if buttons(port) & button::R2 != 0 {
        1.0
    } else {
        0.0
    }
}

/// Sets controller vibration motors on `port` (`strong` low-frequency thump, `weak` high-frequency buzz, `0.0..=1.0`).
pub fn rumble(port: u32, strong: f32, weak: f32) {
    unsafe { sys::rumble(port as i32, strong.clamp(0.0, 1.0), weak.clamp(0.0, 1.0)) };
}

/// Current internal rendering resolution `(width, height)` configured in RetroArch Core Options.
pub fn screen_size() -> (u32, u32) {
    let packed = unsafe { sys::screen_size() };
    let w = (packed >> 16) & 0xFFFF;
    let h = packed & 0xFFFF;
    if w > 0 && h > 0 { (w, h) } else { (640, 360) }
}

/// Reads the current value of a RetroArch Core Option (for example `"rustro_quality"`).
pub fn option(key: &str) -> Option<String> {
    let mut buf = [0u8; 64];
    let len = unsafe { sys::option(key.as_ptr(), key.len(), buf.as_mut_ptr(), buf.len()) };
    if len == 0 {
        return None;
    }
    String::from_utf8(buf[..len].to_vec()).ok()
}

/// Graphics quality preset exposed in RetroArch Quick Menu > Core Options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub fn parse(value: &str) -> Option<Quality> {
        match value {
            "low" => Some(Quality::Low),
            "medium" => Some(Quality::Medium),
            "high" => Some(Quality::High),
            "ultra" => Some(Quality::Ultra),
            _ => None,
        }
    }
}

/// Returns the Core Options quality override, or `None` when set to "Game Default" (`auto`).
pub fn quality() -> Option<Quality> {
    option("rustro_quality").as_deref().and_then(Quality::parse)
}

/// Preferred camera framing exposed in RetroArch Quick Menu > Core Options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    Chase,
    Wide,
}

impl CameraMode {
    pub fn parse(value: &str) -> Option<CameraMode> {
        match value {
            "chase" => Some(CameraMode::Chase),
            "wide" => Some(CameraMode::Wide),
            _ => None,
        }
    }
}

/// Returns the Core Options camera override, or `None` when set to "Game Default" (`auto`).
pub fn camera_mode() -> Option<CameraMode> {
    option("rustro_camera").as_deref().and_then(CameraMode::parse)
}

/// Player nickname configured in RetroArch Settings > User > Accounts, if any.
pub fn username() -> Option<String> {
    let mut buf = [0u8; 64];
    let len = unsafe { sys::username(buf.as_mut_ptr(), buf.len()) };
    if len == 0 {
        return None;
    }
    let s = String::from_utf8_lossy(&buf[..len]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// RetroArch UI language (`retro_language` subset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Japanese,
    French,
    Spanish,
    German,
    Italian,
    Dutch,
    Portuguese,
    Other(u32),
}

impl Language {
    pub fn from_id(id: u32) -> Language {
        match id {
            0 => Language::English,
            1 => Language::Japanese,
            2 => Language::French,
            3 => Language::Spanish,
            4 => Language::German,
            5 => Language::Italian,
            6 => Language::Dutch,
            7 | 18 => Language::Portuguese,
            other => Language::Other(other),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Japanese => "ja",
            Language::French => "fr",
            Language::Spanish => "es",
            Language::German => "de",
            Language::Italian => "it",
            Language::Dutch => "nl",
            Language::Portuguese => "pt",
            Language::Other(_) => "en",
        }
    }
}

pub fn language() -> Language {
    let id = unsafe { sys::language() };
    Language::from_id(id.max(0) as u32)
}

/// Registers a friendly button label for RetroArch's Quick Menu > Controls screen.
/// Pass a single mask from [`button`] (for example [`button::A`]). Call during `Game::start`.
pub fn set_button_label(port: u32, button_mask: u16, label: &str) {
    if let Some(id) = button_id(button_mask) {
        unsafe {
            sys::set_input_label(
                port as i32,
                sys::DEVICE_JOYPAD as i32,
                0,
                id as i32,
                label.as_ptr(),
                label.len(),
            );
        }
    }
}

/// Registers a friendly label for an analog stick axis (`sys::ANALOG_LEFT`/`RIGHT`, `ANALOG_X`/`Y`).
pub fn set_analog_label(port: u32, index: u32, id: u32, label: &str) {
    unsafe {
        sys::set_input_label(
            port as i32,
            sys::DEVICE_ANALOG as i32,
            index as i32,
            id as i32,
            label.as_ptr(),
            label.len(),
        );
    }
}

/// Converts a single-bit [`button`] mask into its libretro RetroPad button ID (`0..16`).
pub fn button_id(mask: u16) -> Option<u32> {
    (mask.count_ones() == 1).then(|| mask.trailing_zeros())
}

/// RetroPad button masks for [`buttons`].
pub mod button {
    pub const B: u16 = 1 << 0;
    pub const Y: u16 = 1 << 1;
    pub const SELECT: u16 = 1 << 2;
    pub const START: u16 = 1 << 3;
    pub const UP: u16 = 1 << 4;
    pub const DOWN: u16 = 1 << 5;
    pub const LEFT: u16 = 1 << 6;
    pub const RIGHT: u16 = 1 << 7;
    pub const A: u16 = 1 << 8;
    pub const X: u16 = 1 << 9;
    pub const L: u16 = 1 << 10;
    pub const R: u16 = 1 << 11;
    pub const L2: u16 = 1 << 12;
    pub const R2: u16 = 1 << 13;
    pub const L3: u16 = 1 << 14;
    pub const R3: u16 = 1 << 15;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analog_normalization_and_deadzone_behave_smoothly() {
        assert_eq!(normalize_axis(0), 0.0);
        assert_eq!(normalize_axis(32767), 1.0);
        assert_eq!(normalize_axis(-32768), -1.0);
        assert_eq!(apply_deadzone(0.10, 0.15), 0.0);
        assert_eq!(apply_deadzone(-0.14, 0.15), 0.0);
        assert!((apply_deadzone(1.0, 0.15) - 1.0).abs() < 1e-5);
        assert!((apply_deadzone(-1.0, 0.15) + 1.0).abs() < 1e-5);
        let mid = apply_deadzone(0.575, 0.15);
        assert!((mid - 0.5).abs() < 1e-4, "midpoint rescaled smoothly: {mid}");
    }

    #[test]
    fn options_languages_and_button_masks_parse_cleanly() {
        assert_eq!(Quality::parse("low"), Some(Quality::Low));
        assert_eq!(Quality::parse("medium"), Some(Quality::Medium));
        assert_eq!(Quality::parse("high"), Some(Quality::High));
        assert_eq!(Quality::parse("ultra"), Some(Quality::Ultra));
        assert_eq!(Quality::parse("auto"), None);
        assert_eq!(CameraMode::parse("chase"), Some(CameraMode::Chase));
        assert_eq!(CameraMode::parse("wide"), Some(CameraMode::Wide));
        assert_eq!(CameraMode::parse("auto"), None);
        assert_eq!(Language::from_id(0), Language::English);
        assert_eq!(Language::from_id(3).code(), "es");
        assert_eq!(button_id(button::B), Some(0));
        assert_eq!(button_id(button::A), Some(8));
        assert_eq!(button_id(button::R3), Some(15));
        assert_eq!(button_id(0), None);
        assert_eq!(button_id(button::A | button::B), None);
    }
}
