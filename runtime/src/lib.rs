//! Ferripak Core: a libretro core that runs WebAssembly games with WAMR and draws through
//! RetroArch's platform GPU context.

mod game;
mod gl;
mod gpu;
mod host;
mod libretro;
mod options;
mod platform;
mod wamr;

use std::ffi::{CStr, CString, c_int, c_uint, c_void};
use std::ptr;
use std::sync::{LazyLock, Mutex};

use game::{Game, ResetOutcome};
use gpu::Gpu;
use libretro::*;
use options::CoreOptions;

/// Bytes of save RAM each game gets.
const SAVE_SIZE: usize = 4096;
/// Max controller ports to query or silence rumble on.
const MAX_PORTS: c_uint = 16;
const RUMBLE_PORTS: c_uint = 4;

#[derive(Clone, Copy)]
struct Frontend {
    environment: Option<EnvironmentFn>,
    video: Option<VideoRefreshFn>,
    input_poll: Option<InputPollFn>,
    input_state: Option<InputStateFn>,
    audio: Option<AudioSampleBatchFn>,
    log: Option<LogPrintfFn>,
    rumble: Option<SetRumbleStateFn>,
}

struct Graphics {
    hw: Option<HwRenderCallback>,
    gpu: Option<Gpu>,
}

#[derive(Default)]
struct InputLabels {
    /// Owns every CString referenced by `descriptors` until `retro_unload_game`.
    strings: Vec<CString>,
    entries: Vec<(u32, u32, u32, u32, usize)>,
    descriptors: Vec<InputDescriptor>,
    dirty: bool,
}

impl InputLabels {
    fn clear(&mut self) {
        self.strings.clear();
        self.entries.clear();
        self.descriptors.clear();
        self.dirty = false;
    }

    fn register(&mut self, port: u32, device: u32, index: u32, id: u32, label: &str) {
        if port >= MAX_PORTS || self.entries.len() >= 128 {
            return;
        }
        let Ok(cstr) = CString::new(label) else {
            return;
        };
        if let Some(existing) = self.entries.iter_mut().find(|e| (e.0, e.1, e.2, e.3) == (port, device, index, id)) {
            self.strings[existing.4] = cstr;
        } else {
            let idx = self.strings.len();
            self.strings.push(cstr);
            self.entries.push((port, device, index, id, idx));
        }
        self.dirty = true;
    }

    fn build_and_commit(&mut self) {
        if !self.dirty || self.entries.is_empty() {
            return;
        }
        self.descriptors.clear();
        for &(port, device, index, id, str_idx) in &self.entries {
            self.descriptors.push(InputDescriptor {
                port,
                device,
                index,
                id,
                description: self.strings[str_idx].as_ptr(),
            });
        }
        self.descriptors.push(InputDescriptor {
            port: 0,
            device: 0,
            index: 0,
            id: 0,
            description: ptr::null(),
        });
        self.dirty = false;
        let ptr = self.descriptors.as_mut_ptr();
        env_raw(ENV_SET_INPUT_DESCRIPTORS, ptr.cast());
    }
}

static FRONTEND: Mutex<Frontend> = Mutex::new(Frontend {
    environment: None,
    video: None,
    input_poll: None,
    input_state: None,
    audio: None,
    log: None,
    rumble: None,
});
static GRAPHICS: Mutex<Graphics> = Mutex::new(Graphics { hw: None, gpu: None });
static GAME: Mutex<Option<Game>> = Mutex::new(None);
/// The game's save RAM. RetroArch fills it from the game's .srm file after `retro_load_game` and
/// writes it back when the game closes.
static SAVE: Mutex<[u8; SAVE_SIZE]> = Mutex::new([0; SAVE_SIZE]);
static OPTIONS: LazyLock<Mutex<CoreOptions>> = LazyLock::new(|| Mutex::new(CoreOptions::default()));
static INPUT_LABELS: LazyLock<Mutex<InputLabels>> = LazyLock::new(|| Mutex::new(InputLabels::default()));
pub(crate) static STATE_BUF: LazyLock<Mutex<Vec<u8>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn frontend() -> Frontend {
    *FRONTEND.lock().unwrap()
}

fn set_frontend(change: impl FnOnce(&mut Frontend)) {
    change(&mut FRONTEND.lock().unwrap());
}

fn env_raw(cmd: c_uint, data: *mut c_void) -> bool {
    match frontend().environment {
        Some(environment) => unsafe { environment(cmd, data) },
        None => false,
    }
}

fn environment<T>(cmd: c_uint, data: &mut T) -> bool {
    env_raw(cmd, (data as *mut T).cast())
}

fn log(level: c_int, message: &str) {
    let text = CString::new(message).unwrap_or_default();
    match frontend().log {
        Some(log) => unsafe { log(level, c"[Ferripak Core] %s\n".as_ptr(), text.as_ptr()) },
        None => eprintln!("[Ferripak Core] {message}"),
    }
}

/// Shows a message on screen for about five seconds and logs it.
fn notify(level: c_int, message: &str) {
    log(level, message);
    let text = CString::new(message).unwrap_or_default();
    let mut shown = Message { msg: text.as_ptr(), frames: 300 };
    environment(ENV_SET_MESSAGE, &mut shown);
}

/// The RetroPad buttons held on `port`, one bit per libretro button id (B is bit 0).
fn buttons(port: c_uint) -> u16 {
    let Some(state) = frontend().input_state.filter(|_| port < MAX_PORTS) else { return 0 };
    (0..16).filter(|&id| unsafe { state(port, DEVICE_JOYPAD, 0, id) } != 0).fold(0, |mask, id| mask | 1 << id)
}

/// Reads an analog stick axis or analog button from RetroArch (`-32768..=32767`).
fn analog_value(port: c_uint, index: c_uint, id: c_uint) -> i16 {
    let Some(state) = frontend().input_state.filter(|_| port < MAX_PORTS) else { return 0 };
    unsafe { state(port, DEVICE_ANALOG, index, id) }
}

/// Sets controller vibration strength (0.0..=1.0) on both motors, honoring the rumble Core Option.
fn set_rumble(port: c_uint, strong: f32, weak: f32) {
    if port >= MAX_PORTS {
        return;
    }
    let Some(rumble) = frontend().rumble else { return };
    let enabled = OPTIONS.lock().unwrap().rumble;
    let to_u16 = |v: f32| {
        if !enabled || !v.is_finite() {
            0
        } else {
            (v.clamp(0.0, 1.0) * u16::MAX as f32).round() as u16
        }
    };
    unsafe {
        rumble(port, RUMBLE_STRONG, to_u16(strong));
        rumble(port, RUMBLE_WEAK, to_u16(weak));
    }
}

/// Immediately stops vibration on active controller ports (called on reset, unload, trap, or mute).
fn silence_rumble() {
    let Some(rumble) = frontend().rumble else { return };
    for port in 0..RUMBLE_PORTS {
        unsafe {
            rumble(port, RUMBLE_STRONG, 0);
            rumble(port, RUMBLE_WEAK, 0);
        }
    }
}

fn get_option(key: &str) -> Option<String> {
    OPTIONS.lock().unwrap().get(key, env_raw)
}

fn screen_dimensions() -> (u32, u32) {
    let opts = OPTIONS.lock().unwrap();
    (opts.width, opts.height)
}

fn player_username() -> String {
    let mut ptr: *const std::ffi::c_char = ptr::null();
    if environment(ENV_GET_USERNAME, &mut ptr) && !ptr.is_null() {
        unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

fn player_language() -> u32 {
    let mut lang: c_uint = 0;
    if environment(ENV_GET_LANGUAGE, &mut lang) { lang } else { 0 }
}

fn register_input_label(port: u32, device: u32, index: u32, id: u32, label: &str) {
    INPUT_LABELS.lock().unwrap().register(port, device, index, id, label);
}

fn commit_input_descriptors() {
    INPUT_LABELS.lock().unwrap().build_and_commit();
}

pub(crate) fn clear_state_buf() {
    STATE_BUF.lock().unwrap().clear();
}

pub(crate) fn set_state_buf(data: &[u8]) {
    let mut buf = STATE_BUF.lock().unwrap();
    buf.clear();
    buf.extend_from_slice(data);
}

pub(crate) fn take_state_buf() -> Vec<u8> {
    std::mem::take(&mut *STATE_BUF.lock().unwrap())
}

fn av_info(width: u32, height: u32) -> SystemAvInfo {
    SystemAvInfo {
        geometry: GameGeometry {
            base_width: width,
            base_height: height,
            // RetroArch's framebuffer covers the max size, and clearing it costs the Pi's GPU per
            // pixel, so max matches the selected resolution (640x360 by default).
            max_width: width,
            max_height: height,
            aspect_ratio: width as f32 / height as f32,
        },
        timing: SystemTiming { fps: 60.0, sample_rate: 48000.0 },
    }
}

/// Checks whether the user changed any Core Option in RetroArch's Quick Menu and applies it live.
fn sync_options() {
    let mut updated = false;
    if !environment(ENV_GET_VARIABLE_UPDATE, &mut updated) || !updated {
        return;
    }
    let (resized, width, height, rumble_enabled) = {
        let mut opts = OPTIONS.lock().unwrap();
        let resized = opts.refresh(env_raw);
        (resized, opts.width, opts.height, opts.rumble)
    };
    if !rumble_enabled {
        silence_rumble();
    }
    if resized {
        let mut info = av_info(width, height);
        environment(ENV_SET_SYSTEM_AV_INFO, &mut info);
    }
}

/// Sends interleaved 16-bit stereo samples to RetroArch.
fn play_audio(samples: &[i16]) {
    if let Some(audio) = frontend().audio.filter(|_| !samples.is_empty()) {
        unsafe { audio(samples.as_ptr(), samples.len() / 2) };
    }
}

/// Runs `call` on the GPU if the context is ready. Game code calls this from inside `update`.
fn with_gpu<T>(call: impl FnOnce(&mut Gpu) -> T) -> Option<T> {
    GRAPHICS.lock().unwrap().gpu.as_mut().map(call)
}

unsafe extern "C" fn context_reset() {
    let rebuilt = {
        let mut graphics = GRAPHICS.lock().unwrap();
        let Some(hw) = graphics.hw else {
            log(LOG_ERROR, "RetroArch reset graphics without a hardware context");
            return;
        };
        match platform::initialize(hw) {
            Ok(gl) => {
                log(LOG_INFO, &format!("GL ready: {} on {}", gl.string(gl::VERSION), gl.string(gl::RENDERER)));
                graphics.gpu = Some(Gpu::new(gl));
                true
            }
            Err(error) => {
                notify(LOG_ERROR, &error);
                false
            }
        }
    };
    if rebuilt && let Some(game) = GAME.lock().unwrap().as_mut() {
        game.on_context_reset();
    }
}

/// RetroArch calls this with the context still current, before it unloads the game or rebuilds
/// the context. A rebuilt context starts empty, so the game's old handles stop working.
unsafe extern "C" fn context_destroy() {
    if let Some(mut gpu) = GRAPHICS.lock().unwrap().gpu.take() {
        gpu.delete_all();
    }
    platform::close();
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_environment(callback: Option<EnvironmentFn>) {
    // Metadata probes also call this on an already loaded core. Do not reset its live settings.
    set_frontend(|frontend| frontend.environment = callback);
    options::register(env_raw);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_video_refresh(callback: Option<VideoRefreshFn>) {
    set_frontend(|frontend| frontend.video = callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_audio_sample(_callback: Option<AudioSampleFn>) {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_audio_sample_batch(callback: Option<AudioSampleBatchFn>) {
    set_frontend(|frontend| frontend.audio = callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_input_poll(callback: Option<InputPollFn>) {
    set_frontend(|frontend| frontend.input_poll = callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_input_state(callback: Option<InputStateFn>) {
    set_frontend(|frontend| frontend.input_state = callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_init() {
    let mut logging = LogCallback { log: None };
    environment(ENV_GET_LOG_INTERFACE, &mut logging);
    set_frontend(|frontend| {
        frontend.log = logging.log;
        frontend.rumble = None;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_deinit() {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_api_version() -> c_uint {
    API_VERSION
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_get_system_info(info: *mut SystemInfo) {
    unsafe {
        info.write(SystemInfo {
            library_name: c"Ferripak Core".as_ptr(),
            library_version: concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(),
            valid_extensions: c"wasm|aot".as_ptr(),
            need_fullpath: false,
            block_extract: false,
        })
    };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_get_system_av_info(info: *mut SystemAvInfo) {
    let (width, height) = screen_dimensions();
    unsafe { info.write(av_info(width, height)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_set_controller_port_device(_port: c_uint, _device: c_uint) {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_reset() {
    silence_rumble();
    let outcome = match GAME.lock().unwrap().as_mut() {
        Some(game) => game.reset(),
        None => return,
    };
    match outcome {
        Ok(ResetOutcome::Hard) => {
            INPUT_LABELS.lock().unwrap().clear();
            with_gpu(Gpu::delete_game_objects);
        }
        Ok(ResetOutcome::Soft | ResetOutcome::Skipped) => {}
        Err(trap) => notify(LOG_ERROR, &format!("The game stopped on reset: {trap}")),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_load_game(info: *const GameInfo) -> bool {
    let Some(info) = (unsafe { info.as_ref() }).filter(|info| !info.data.is_null()) else {
        notify(LOG_ERROR, "Pick a .wasm or .aot game to play");
        return false;
    };
    OPTIONS.lock().unwrap().refresh(env_raw);

    let mut rumble = RumbleInterface { set_rumble_state: None };
    if environment(ENV_GET_RUMBLE_INTERFACE, &mut rumble) {
        set_frontend(|frontend| frontend.rumble = rumble.set_rumble_state);
    }

    let bytes = unsafe { std::slice::from_raw_parts(info.data.cast::<u8>(), info.size) }.to_vec();
    let game = match Game::load(bytes) {
        Ok(game) => game,
        Err(error) => {
            notify(LOG_ERROR, &format!("This game can't start: {error}"));
            return false;
        }
    };
    log(LOG_INFO, if game.is_native() { "Loaded native (.aot) code" } else { "Loaded bytecode (.wasm) in the interpreter" });

    let mut format = PIXEL_FORMAT_XRGB8888;
    environment(ENV_SET_PIXEL_FORMAT, &mut format);
    let mut hw = platform::graphics_context(context_reset, context_destroy);
    if !environment(ENV_SET_HW_RENDER, &mut hw) {
        log(LOG_ERROR, platform::CONTEXT_ERROR);
        return false;
    }
    GRAPHICS.lock().unwrap().hw = Some(hw);
    *SAVE.lock().unwrap() = [0; SAVE_SIZE];
    INPUT_LABELS.lock().unwrap().clear();
    clear_state_buf();
    *GAME.lock().unwrap() = Some(game);
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_load_game_special(_type: c_uint, _info: *const GameInfo, _count: usize) -> bool {
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_unload_game() {
    silence_rumble();
    *GAME.lock().unwrap() = None;
    INPUT_LABELS.lock().unwrap().clear();
    clear_state_buf();
    let mut graphics = GRAPHICS.lock().unwrap();
    graphics.gpu = None;
    graphics.hw = None;
    platform::close();
}

/// Points GL at RetroArch's framebuffer for this frame. False until the context is ready.
fn begin_frame(width: u32, height: u32) -> bool {
    let mut graphics = GRAPHICS.lock().unwrap();
    let hw = graphics.hw;
    let (Some(gpu), Some(hw)) = (&mut graphics.gpu, hw) else { return false };
    if let Err(error) = platform::begin(width, height) {
        notify(LOG_ERROR, &error);
        return false;
    }
    let framebuffer = hw.get_current_framebuffer.map_or(0, |current| unsafe { current() });
    gpu.begin_frame(framebuffer as u32, width as i32, height as i32);
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_run() {
    sync_options();
    let (width, height) = screen_dimensions();
    let frontend = frontend();
    if let Some(poll) = frontend.input_poll {
        unsafe { poll() };
    }
    // The game's GL calls lock GRAPHICS themselves, so it must be free while the game runs.
    let began = begin_frame(width, height);
    let mut drew = began
        && match GAME.lock().unwrap().as_mut().map(|g| g.frame(commit_input_descriptors)) {
            Some(Ok(drew)) => drew,
            Some(Err(trap)) => {
                silence_rumble();
                notify(LOG_ERROR, &format!("The game stopped: {trap}"));
                false
            }
            None => false,
        };
    with_gpu(Gpu::reset);
    if began && let Err(error) = platform::finish() {
        notify(LOG_ERROR, &error);
        drew = false;
    }
    if let Some(video) = frontend.video {
        let frame = if drew { HW_FRAME_BUFFER_VALID } else { ptr::null() };
        unsafe { video(frame, width, height, 0) };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_get_region() -> c_uint {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_serialize_size() -> usize {
    GAME.lock().unwrap().as_ref().map_or(0, Game::serialize_size)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_serialize(data: *mut c_void, size: usize) -> bool {
    if data.is_null() {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(data.cast::<u8>(), size) };
    GAME.lock().unwrap().as_ref().is_some_and(|game| game.serialize(slice))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn retro_unserialize(data: *const c_void, size: usize) -> bool {
    if data.is_null() {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) };
    GAME.lock().unwrap().as_mut().is_some_and(|game| game.unserialize(slice))
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_cheat_reset() {}

#[unsafe(no_mangle)]
pub extern "C" fn retro_cheat_set(_index: c_uint, _enabled: bool, _code: *const std::ffi::c_char) {}

/// RetroArch reads and writes the save RAM through this pointer, between calls into the game.
#[unsafe(no_mangle)]
pub extern "C" fn retro_get_memory_data(id: c_uint) -> *mut c_void {
    if id == MEMORY_SAVE_RAM { SAVE.lock().unwrap().as_mut_ptr().cast() } else { ptr::null_mut() }
}

#[unsafe(no_mangle)]
pub extern "C" fn retro_get_memory_size(id: c_uint) -> usize {
    if id == MEMORY_SAVE_RAM { SAVE_SIZE } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // Serialize tests touching process-wide static frontend state.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct MockEnv {
        options_version: u32,
        registered_v2: bool,
        registered_v1: bool,
        vars: HashMap<String, CString>,
        var_updated: bool,
        av_updates: Vec<(u32, u32)>,
        descriptors: Vec<(u32, u32, u32, u32, String)>,
        username: Option<CString>,
        language: u32,
        rumbles: Vec<(u32, i32, u16)>,
        analog: HashMap<(u32, u32, u32), i16>,
    }

    static MOCK_ENV: LazyLock<Mutex<MockEnv>> = LazyLock::new(|| Mutex::new(MockEnv::default()));
    static MOCK_GAME_COUNTER: Mutex<u32> = Mutex::new(0);
    static MOCK_SAVED_BYTES: LazyLock<Mutex<Vec<u8>>> = LazyLock::new(|| Mutex::new(Vec::new()));

    unsafe extern "C" fn mock_rumble(port: c_uint, effect: c_int, strength: u16) -> bool {
        MOCK_ENV.lock().unwrap().rumbles.push((port, effect, strength));
        true
    }

    unsafe extern "C" fn mock_input_state(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16 {
        if device == DEVICE_ANALOG {
            *MOCK_ENV.lock().unwrap().analog.get(&(port, index, id)).unwrap_or(&0)
        } else {
            0
        }
    }

    unsafe extern "C" fn mock_env(cmd: c_uint, data: *mut c_void) -> bool {
        let mut env = MOCK_ENV.lock().unwrap();
        match cmd {
            ENV_GET_CORE_OPTIONS_VERSION => {
                unsafe { *(data.cast::<c_uint>()) = env.options_version };
                true
            }
            ENV_SET_CORE_OPTIONS_V2 => {
                env.registered_v2 = true;
                true
            }
            ENV_SET_VARIABLES => {
                env.registered_v1 = true;
                true
            }
            ENV_GET_VARIABLE => {
                let var = unsafe { &mut *(data.cast::<Variable>()) };
                let key = unsafe { CStr::from_ptr(var.key) }.to_string_lossy();
                if let Some(val) = env.vars.get(key.as_ref()) {
                    var.value = val.as_ptr();
                } else {
                    var.value = ptr::null();
                }
                true
            }
            ENV_GET_VARIABLE_UPDATE => {
                unsafe { *(data.cast::<bool>()) = env.var_updated };
                env.var_updated = false;
                true
            }
            ENV_SET_SYSTEM_AV_INFO => {
                let av = unsafe { *(data.cast::<SystemAvInfo>()) };
                env.av_updates.push((av.geometry.base_width, av.geometry.base_height));
                true
            }
            ENV_GET_RUMBLE_INTERFACE => {
                unsafe { (*(data.cast::<RumbleInterface>())).set_rumble_state = Some(mock_rumble) };
                true
            }
            ENV_GET_USERNAME => {
                let ptr = env.username.as_ref().map_or(ptr::null(), |s| s.as_ptr());
                unsafe { *(data.cast::<*const std::ffi::c_char>()) = ptr };
                true
            }
            ENV_GET_LANGUAGE => {
                unsafe { *(data.cast::<c_uint>()) = env.language };
                true
            }
            ENV_SET_INPUT_DESCRIPTORS => {
                env.descriptors.clear();
                let mut p = data.cast::<InputDescriptor>();
                loop {
                    let d = unsafe { *p };
                    if d.description.is_null() {
                        break;
                    }
                    let label = unsafe { CStr::from_ptr(d.description) }.to_string_lossy().into_owned();
                    env.descriptors.push((d.port, d.device, d.index, d.id, label));
                    p = unsafe { p.add(1) };
                }
                true
            }
            ENV_SET_PIXEL_FORMAT | ENV_SET_HW_RENDER | ENV_SET_MESSAGE => true,
            _ => false,
        }
    }

    fn setup_env(options_version: u32) {
        let mut env = MOCK_ENV.lock().unwrap();
        *env = MockEnv::default();
        env.options_version = options_version;
        drop(env);
        *OPTIONS.lock().unwrap() = CoreOptions::default();
        INPUT_LABELS.lock().unwrap().clear();
        clear_state_buf();
        retro_set_environment(Some(mock_env));
        retro_set_input_state(Some(mock_input_state));
    }

    #[test]
    fn core_options_prefer_v2_and_fall_back_to_v1_and_resize_live() {
        let _guard = TEST_LOCK.lock().unwrap();
        setup_env(2);
        {
            let env = MOCK_ENV.lock().unwrap();
            assert!(env.registered_v2);
            assert!(!env.registered_v1);
        }
        assert_eq!(screen_dimensions(), (640, 360));
        assert_eq!(get_option("rustro_quality").as_deref(), Some("auto"));

        // Switch quality and resolution live via RetroArch Quick Menu.
        {
            let mut env = MOCK_ENV.lock().unwrap();
            env.vars.insert("rustro_quality".into(), CString::new("ultra").unwrap());
            env.vars.insert("rustro_resolution".into(), CString::new("3840x2160").unwrap());
            env.var_updated = true;
        }
        sync_options();
        assert_eq!(get_option("rustro_quality").as_deref(), Some("ultra"));
        assert_eq!(screen_dimensions(), (3840, 2160));
        assert_eq!(MOCK_ENV.lock().unwrap().av_updates, vec![(3840, 2160)]);

        unsafe extern "C" fn metadata_probe(_cmd: c_uint, _data: *mut c_void) -> bool {
            false
        }
        retro_set_environment(Some(metadata_probe));
        assert_eq!(screen_dimensions(), (3840, 2160));
        assert_eq!(get_option("rustro_quality").as_deref(), Some("ultra"));
        retro_set_environment(Some(mock_env));

        // Legacy frontend (v1) registers legacy variables cleanly.
        setup_env(0);
        let env = MOCK_ENV.lock().unwrap();
        assert!(!env.registered_v2);
        assert!(env.registered_v1);
    }

    #[test]
    fn analog_rumble_username_language_and_input_descriptors_roundtrip() {
        let _guard = TEST_LOCK.lock().unwrap();
        setup_env(2);
        {
            let mut env = MOCK_ENV.lock().unwrap();
            env.username = Some(CString::new("BasicLines").unwrap());
            env.language = 3; // Spanish
            env.analog.insert((0, DEVICE_INDEX_ANALOG_LEFT, DEVICE_ID_ANALOG_X), -16384);
            env.analog.insert((0, DEVICE_INDEX_ANALOG_BUTTON, 13), 32767);
        }
        let dummy = b"WASM";
        let info = GameInfo { path: ptr::null(), data: dummy.as_ptr().cast(), size: dummy.len(), meta: ptr::null() };
        assert!(retro_load_game(&info));

        assert_eq!(player_username(), "BasicLines");
        assert_eq!(player_language(), 3);
        assert_eq!(analog_value(0, DEVICE_INDEX_ANALOG_LEFT, DEVICE_ID_ANALOG_X), -16384);
        assert_eq!(analog_value(0, DEVICE_INDEX_ANALOG_BUTTON, 13), 32767);

        // Rumble honors strength clamping and the rustro_rumble Core Option.
        set_rumble(0, 0.5, 1.0);
        {
            let rumbles = &MOCK_ENV.lock().unwrap().rumbles;
            assert_eq!(rumbles.len(), 2);
            assert!(rumbles[0].2 > 32000 && rumbles[0].2 < 33500);
            assert_eq!(rumbles[1].2, 65535);
        }
        {
            let mut env = MOCK_ENV.lock().unwrap();
            env.vars.insert("rustro_rumble".into(), CString::new("off").unwrap());
            env.var_updated = true;
            env.rumbles.clear();
        }
        sync_options();
        // Turning rumble off immediately silences motors.
        assert!(MOCK_ENV.lock().unwrap().rumbles.iter().all(|r| r.2 == 0));
        MOCK_ENV.lock().unwrap().rumbles.clear();
        set_rumble(0, 1.0, 1.0);
        assert!(MOCK_ENV.lock().unwrap().rumbles.iter().all(|r| r.2 == 0));

        // Game-registered input descriptors commit cleanly to RetroArch.
        register_input_label(0, DEVICE_JOYPAD, 0, 8, "Accelerate");
        register_input_label(0, DEVICE_ANALOG, DEVICE_INDEX_ANALOG_LEFT, DEVICE_ID_ANALOG_X, "Steer");
        commit_input_descriptors();
        let descs = MOCK_ENV.lock().unwrap().descriptors.clone();
        assert_eq!(descs.len(), 2);
        assert_eq!(descs[0].4, "Accelerate");
        assert_eq!(descs[1].4, "Steer");

        retro_unload_game();
    }

    #[test]
    fn save_states_and_reset_work_for_both_soft_and_hard_reset_games() {
        let _guard = TEST_LOCK.lock().unwrap();
        setup_env(2);
        *MOCK_GAME_COUNTER.lock().unwrap() = 0;
        *MOCK_SAVED_BYTES.lock().unwrap() = Vec::new();
        *wamr::mock::INSTANTIATIONS.lock().unwrap() = 0;
        {
            let mut cfg = wamr::mock::MOCK_CONFIG.lock().unwrap();
            cfg.has_reset = true;
            cfg.has_state = true;
            cfg.handler = |name, results| {
                match name {
                    "rustro_api_version" => results[0] = 1,
                    "start" => *MOCK_GAME_COUNTER.lock().unwrap() = 10,
                    "update" => *MOCK_GAME_COUNTER.lock().unwrap() += 1,
                    "reset" => {
                        *MOCK_GAME_COUNTER.lock().unwrap() = 100;
                        results[0] = 1; // soft reset handled
                    }
                    "state_size" => results[0] = 32,
                    "state_save" => {
                        let v = *MOCK_GAME_COUNTER.lock().unwrap();
                        set_state_buf(&v.to_le_bytes());
                        results[0] = 1;
                    }
                    "state_load" => {
                        let buf = STATE_BUF.lock().unwrap().clone();
                        if buf.len() == 4 {
                            *MOCK_GAME_COUNTER.lock().unwrap() =
                                u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
                            results[0] = 1;
                        } else {
                            results[0] = 0;
                        }
                    }
                    _ => {}
                }
                Ok(())
            };
        }

        let dummy = b"WASM";
        let info = GameInfo { path: ptr::null(), data: dummy.as_ptr().cast(), size: dummy.len(), meta: ptr::null() };
        assert!(retro_load_game(&info));
        // Header (8) + capacity (32) = 40 bytes constant size for Rewind/Save States.
        assert_eq!(retro_serialize_size(), 40);

        // Run 3 frames (start sets 10, 3 updates -> 13).
        for _ in 0..3 {
            GAME.lock().unwrap().as_mut().unwrap().frame(|| {}).unwrap();
        }
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 13);

        // Serialize state, mutate state via soft reset, then restore state!
        let mut snap = vec![0xAAu8; 40];
        assert!(unsafe { retro_serialize(snap.as_mut_ptr().cast(), snap.len()) });
        assert_eq!(&snap[..4], b"RSTS");
        assert_eq!(u32::from_le_bytes([snap[4], snap[5], snap[6], snap[7]]), 4);
        assert!(snap[12..40].iter().all(|&b| b == 0), "trailing bytes zero-padded for rewind");

        retro_reset();
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 100);
        assert_eq!(*wamr::mock::INSTANTIATIONS.lock().unwrap(), 1, "soft reset keeps instance");

        // Reject corrupted magic or truncated length.
        let mut bad = snap.clone();
        bad[0] = b'X';
        assert!(!unsafe { retro_unserialize(bad.as_ptr().cast(), bad.len()) });
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 100);

        // Valid restore recovers exact counter = 13.
        assert!(unsafe { retro_unserialize(snap.as_ptr().cast(), snap.len()) });
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 13);

        // Legacy game without `reset` export performs hard reset via re-instantiation.
        wamr::mock::MOCK_CONFIG.lock().unwrap().has_reset = false;
        retro_unload_game();
        assert!(retro_load_game(&info));
        let inst_before = *wamr::mock::INSTANTIATIONS.lock().unwrap();
        GAME.lock().unwrap().as_mut().unwrap().frame(|| {}).unwrap();
        retro_reset();
        assert_eq!(*wamr::mock::INSTANTIATIONS.lock().unwrap(), inst_before + 1, "hard reset re-instantiates");

        // Context reset mid-game snapshots state, re-instantiates, runs start(), and restores state!
        assert!(retro_load_game(&info));
        for _ in 0..5 {
            GAME.lock().unwrap().as_mut().unwrap().frame(|| {}).unwrap();
        }
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 15);
        GAME.lock().unwrap().as_mut().unwrap().on_context_reset();
        // Next frame runs start() (which sets counter = 10), restores snapshot (15), then update (+1 = 16).
        GAME.lock().unwrap().as_mut().unwrap().frame(|| {}).unwrap();
        assert_eq!(*MOCK_GAME_COUNTER.lock().unwrap(), 16);

        retro_unload_game();
    }
}

