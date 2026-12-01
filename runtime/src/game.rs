//! One running game: WAMR, the loaded module, optional reset/save-state hooks and its instance.

use crate::host;
use crate::wamr::{ExecEnv, Function, Instance, Module, Runtime};

/// The host API version this core implements. Games export `rustro_api_version` returning it.
pub const API_VERSION: u32 = 1;
/// WebAssembly operand stack for the interpreter. Rust games keep their own stack in memory.
const STACK_BYTES: u32 = 256 * 1024;
/// Upper bound on per-game serialized state so a faulty game can't exhaust RetroArch's rewind buffer.
pub const MAX_STATE_CAPACITY: usize = 256 * 1024;
const STATE_HEADER: usize = 8;
const STATE_MAGIC: [u8; 4] = *b"RSTS";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Starting,
    Running,
    Crashed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResetOutcome {
    /// No work needed (game hasn't run `start` yet).
    Skipped,
    /// Game handled soft reset in-place; GPU objects remain valid.
    Soft,
    /// WAMR instance was rebuilt from scratch; caller must delete old GPU objects.
    Hard,
}

struct Exports {
    start: Function,
    update: Function,
    reset: Option<Function>,
    state_save: Option<Function>,
    state_load: Option<Function>,
    state_capacity: usize,
}

/// Fields drop top to bottom, which is the reverse of the order WAMR created them in.
pub struct Game {
    env: Option<ExecEnv>,
    instance: Option<Instance>,
    module: Module,
    _runtime: Runtime,
    exports: Exports,
    stage: Stage,
    /// Serialized state waiting to be applied right after `start()` (e.g., after a GL context rebuild).
    pending_restore: Option<Vec<u8>>,
}

// Libretro drives the core from one thread, so the WAMR handles never cross threads.
unsafe impl Send for Game {}

impl Game {
    pub fn load(bytes: Vec<u8>) -> Result<Game, String> {
        let runtime = host::start_runtime()?;
        let module = Module::load(bytes)?;
        let (instance, env, exports) = instantiate(&module)?;
        Ok(Game {
            env: Some(env),
            instance: Some(instance),
            module,
            _runtime: runtime,
            exports,
            stage: Stage::Starting,
            pending_restore: None,
        })
    }

    pub fn is_native(&self) -> bool {
        self.module.is_native()
    }

    /// Runs the game's code for one frame: `start` the first time, then `update`. After a trap
    /// the game stays stopped and this returns false. Invokes `on_started` right after `start()`.
    pub fn frame(&mut self, on_started: impl FnOnce()) -> Result<bool, String> {
        let result = match self.stage {
            Stage::Crashed => return Ok(false),
            Stage::Starting => {
                self.call_void(self.exports.start)?;
                on_started();
                if let Some(payload) = self.pending_restore.take() {
                    let _ = self.apply_payload(&payload);
                }
                self.call_void(self.exports.update)
            }
            Stage::Running => self.call_void(self.exports.update),
        };
        self.stage = if result.is_ok() { Stage::Running } else { Stage::Crashed };
        result.map(|()| true)
    }

    /// Resets the game: tries its optional `reset()` export first, otherwise rebuilds the WAMR
    /// instance cleanly from the loaded module so every game supports RetroArch Restart.
    pub fn reset(&mut self) -> Result<ResetOutcome, String> {
        self.pending_restore = None;
        if self.stage == Stage::Starting {
            return Ok(ResetOutcome::Skipped);
        }
        if self.stage == Stage::Running
            && let Some(reset_fn) = self.exports.reset
        {
            match self.call_u32(reset_fn) {
                Ok(1..) => return Ok(ResetOutcome::Soft),
                Ok(0) => {} // Game opted into full re-instantiation fallback.
                Err(err) => {
                    self.stage = Stage::Crashed;
                    return Err(err);
                }
            }
        }
        self.reinstantiate()?;
        Ok(ResetOutcome::Hard)
    }

    /// Called when RetroArch destroys and rebuilds the GL context (for example after changing
    /// internal resolution). Preserves gameplay state if the game supports save states, then
    /// schedules `start()` on the next frame to rebuild GPU resources.
    pub fn on_context_reset(&mut self) {
        if self.stage != Stage::Running {
            return;
        }
        if let Some(payload) = self.capture_payload() {
            self.pending_restore = Some(payload);
        }
        if self.reinstantiate().is_err() {
            self.stage = Stage::Crashed;
        }
    }

    /// Fixed buffer size RetroArch should allocate for save states and rewind, or 0 if unsupported.
    pub fn serialize_size(&self) -> usize {
        if self.exports.state_capacity == 0
            || self.exports.state_save.is_none()
            || self.exports.state_load.is_none()
        {
            return 0;
        }
        STATE_HEADER + self.exports.state_capacity
    }

    pub fn serialize(&self, out: &mut [u8]) -> bool {
        let total = self.serialize_size();
        if total == 0 || out.len() < total || self.stage != Stage::Running {
            return false;
        }
        let Some(payload) = self.capture_payload() else {
            return false;
        };
        if payload.len() > self.exports.state_capacity {
            return false;
        }
        out[..4].copy_from_slice(&STATE_MAGIC);
        out[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        out[8..8 + payload.len()].copy_from_slice(&payload);
        out[8 + payload.len()..total].fill(0);
        true
    }

    pub fn unserialize(&mut self, data: &[u8]) -> bool {
        let total = self.serialize_size();
        if total == 0 || data.len() < STATE_HEADER || &data[..4] != STATE_MAGIC {
            return false;
        }
        let len = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        if len > self.exports.state_capacity || STATE_HEADER + len > data.len() {
            return false;
        }
        let payload = &data[STATE_HEADER..STATE_HEADER + len];
        match self.stage {
            Stage::Running => self.apply_payload(payload),
            Stage::Starting => {
                self.pending_restore = Some(payload.to_vec());
                true
            }
            Stage::Crashed => {
                if self.reinstantiate().is_err() {
                    return false;
                }
                self.pending_restore = Some(payload.to_vec());
                true
            }
        }
    }

    fn capture_payload(&self) -> Option<Vec<u8>> {
        let save_fn = self.exports.state_save?;
        crate::clear_state_buf();
        let ok = self.call_u32(save_fn).ok()?;
        if ok == 0 {
            return None;
        }
        Some(crate::take_state_buf())
    }

    fn apply_payload(&self, payload: &[u8]) -> bool {
        let Some(load_fn) = self.exports.state_load else {
            return false;
        };
        crate::set_state_buf(payload);
        let ok = self.call_u32(load_fn).unwrap_or(0) != 0;
        crate::clear_state_buf();
        ok
    }

    fn reinstantiate(&mut self) -> Result<(), String> {
        // Drop ExecEnv before Instance so WAMR tears them down in reverse creation order.
        self.env = None;
        self.instance = None;
        let (instance, env, exports) = instantiate(&self.module)?;
        self.instance = Some(instance);
        self.env = Some(env);
        self.exports = exports;
        self.stage = Stage::Starting;
        Ok(())
    }

    fn call_void(&self, function: Function) -> Result<(), String> {
        let (Some(env), Some(instance)) = (&self.env, &self.instance) else {
            return Err("game instance is not ready".into());
        };
        env.call(instance, function, &mut [])
    }

    fn call_u32(&self, function: Function) -> Result<u32, String> {
        let (Some(env), Some(instance)) = (&self.env, &self.instance) else {
            return Err("game instance is not ready".into());
        };
        let mut result = [0u32];
        env.call(instance, function, &mut result)?;
        Ok(result[0])
    }
}

fn instantiate(module: &Module) -> Result<(Instance, ExecEnv, Exports), String> {
    let instance = Instance::new(module, STACK_BYTES)?;
    let env = ExecEnv::new(&instance, STACK_BYTES)?;

    let version = instance.function(c"rustro_api_version", 0, 1)?;
    let mut result = [0];
    env.call(&instance, version, &mut result)?;
    if result[0] != API_VERSION {
        return Err(format!("it needs Ferripak API {}, and this core runs API {API_VERSION}", result[0]));
    }
    let start = instance.function(c"start", 0, 0)?;
    let update = instance.function(c"update", 0, 0)?;
    let reset = instance.optional_function(c"reset", 0, 1)?;
    let state_size_fn = instance.optional_function(c"state_size", 0, 1)?;
    let state_save = instance.optional_function(c"state_save", 0, 1)?;
    let state_load = instance.optional_function(c"state_load", 0, 1)?;

    let state_capacity = if let Some(size_fn) = state_size_fn {
        let mut cap = [0u32];
        env.call(&instance, size_fn, &mut cap)?;
        (cap[0] as usize).min(MAX_STATE_CAPACITY)
    } else {
        0
    };

    Ok((
        instance,
        env,
        Exports { start, update, reset, state_save, state_load, state_capacity },
    ))
}

