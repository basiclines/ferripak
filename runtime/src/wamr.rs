//! The slice of WAMR's C API (`core/iwasm/include/wasm_export.h`) that Ferripak uses. Each owner
//! frees its handle when dropped, so declaring them in reverse creation order tears down safely.

use std::ffi::{CStr, c_char, c_void};

#[repr(C)]
pub struct NativeSymbol {
    pub symbol: *const c_char,
    pub function: *const c_void,
    pub signature: *const c_char,
    pub attachment: *mut c_void,
}

#[cfg(not(test))]
mod real {
    use super::*;
    use std::ffi::c_int;

    type Handle = *mut c_void;

    unsafe extern "C" {
        fn wasm_runtime_init() -> bool;
        fn wasm_runtime_destroy();
        fn wasm_runtime_register_natives(module: *const c_char, symbols: *mut NativeSymbol, count: u32) -> bool;
        fn wasm_runtime_load(buffer: *mut u8, size: u32, error: *mut c_char, error_size: u32) -> Handle;
        fn wasm_runtime_unload(module: Handle);
        fn wasm_runtime_get_module_package_type(module: Handle) -> c_int;
        fn wasm_runtime_instantiate(module: Handle, stack: u32, heap: u32, error: *mut c_char, error_size: u32) -> Handle;
        fn wasm_runtime_deinstantiate(instance: Handle);
        fn wasm_runtime_create_exec_env(instance: Handle, stack: u32) -> Handle;
        fn wasm_runtime_destroy_exec_env(env: Handle);
        fn wasm_runtime_lookup_function(instance: Handle, name: *const c_char) -> Handle;
        fn wasm_func_get_param_count(function: Handle, instance: Handle) -> u32;
        fn wasm_func_get_result_count(function: Handle, instance: Handle) -> u32;
        fn wasm_runtime_call_wasm(env: Handle, function: Handle, argc: u32, argv: *mut u32) -> bool;
        fn wasm_runtime_get_exception(instance: Handle) -> *const c_char;
        fn wasm_runtime_get_module_inst(env: Handle) -> Handle;
        fn wasm_runtime_set_exception(instance: Handle, exception: *const c_char);
    }

    const PACKAGE_AOT: c_int = 1;

    /// Traps the game from inside a host function. WAMR stops it once the host function returns,
    /// and keeps about the first 100 bytes of the message.
    pub fn raise(env: *mut c_void, message: &str) {
        let message = std::ffi::CString::new(message).unwrap_or_default();
        unsafe { wasm_runtime_set_exception(wasm_runtime_get_module_inst(env), message.as_ptr()) };
    }

    fn text(error: &[c_char]) -> String {
        unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy().into_owned()
    }

    /// WAMR's process-wide state. Only one may exist at a time.
    pub struct Runtime(());

    impl Runtime {
        /// Starts WAMR and registers the host functions games import from `module`. WAMR keeps the
        /// pointer and sorts the array in place, so it must stay alive and writable while it runs.
        pub fn start(module: &'static CStr, natives: *mut NativeSymbol, count: usize) -> Result<Runtime, String> {
            if !unsafe { wasm_runtime_init() } {
                return Err("WAMR failed to start".into());
            }
            let runtime = Runtime(());
            if !unsafe { wasm_runtime_register_natives(module.as_ptr(), natives, count as u32) } {
                return Err("WAMR refused the host functions".into());
            }
            Ok(runtime)
        }
    }

    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe { wasm_runtime_destroy() };
        }
    }

    /// A loaded game. WAMR may point into the bytes, so they live as long as the module.
    pub struct Module {
        handle: Handle,
        _bytes: Vec<u8>,
    }

    impl Module {
        pub fn load(mut bytes: Vec<u8>) -> Result<Module, String> {
            let size = u32::try_from(bytes.len()).map_err(|_| "the game is larger than 4 GB")?;
            let mut error = [0 as c_char; 128];
            let handle = unsafe { wasm_runtime_load(bytes.as_mut_ptr(), size, error.as_mut_ptr(), error.len() as u32) };
            if handle.is_null() {
                return Err(text(&error));
            }
            Ok(Module { handle, _bytes: bytes })
        }

        /// True for `.aot` native code, false for `.wasm` bytecode run by the interpreter.
        pub fn is_native(&self) -> bool {
            unsafe { wasm_runtime_get_module_package_type(self.handle) == PACKAGE_AOT }
        }
    }

    impl Drop for Module {
        fn drop(&mut self) {
            unsafe { wasm_runtime_unload(self.handle) };
        }
    }

    pub struct Instance(Handle);

    impl Instance {
        pub fn new(module: &Module, stack: u32) -> Result<Instance, String> {
            let mut error = [0 as c_char; 128];
            let handle =
                unsafe { wasm_runtime_instantiate(module.handle, stack, 0, error.as_mut_ptr(), error.len() as u32) };
            if handle.is_null() {
                return Err(text(&error));
            }
            Ok(Instance(handle))
        }

        /// Finds an exported function and checks how many values it takes and returns.
        pub fn function(&self, name: &CStr, params: u32, results: u32) -> Result<Function, String> {
            self.optional_function(name, params, results)?
                .ok_or_else(|| format!("the game doesn't export {}", name.to_string_lossy()))
        }

        /// Finds an optional exported function, returning `Ok(None)` if absent.
        pub fn optional_function(&self, name: &CStr, params: u32, results: u32) -> Result<Option<Function>, String> {
            let name_text = name.to_string_lossy();
            let handle = unsafe { wasm_runtime_lookup_function(self.0, name.as_ptr()) };
            if handle.is_null() {
                return Ok(None);
            }
            let shape = unsafe { (wasm_func_get_param_count(handle, self.0), wasm_func_get_result_count(handle, self.0)) };
            if shape != (params, results) {
                return Err(format!("{name_text} should take {params} and return {results} values"));
            }
            Ok(Some(Function(handle)))
        }
    }

    impl Drop for Instance {
        fn drop(&mut self) {
            unsafe { wasm_runtime_deinstantiate(self.0) };
        }
    }

    #[derive(Clone, Copy)]
    pub struct Function(Handle);

    pub struct ExecEnv(Handle);

    impl ExecEnv {
        pub fn new(instance: &Instance, stack: u32) -> Result<ExecEnv, String> {
            let handle = unsafe { wasm_runtime_create_exec_env(instance.0, stack) };
            if handle.is_null() {
                return Err("WAMR couldn't create an execution environment".into());
            }
            Ok(ExecEnv(handle))
        }

        /// Calls a function that takes no arguments. `results` must hold every value it returns.
        /// A trap, such as an out-of-bounds memory access, comes back as WAMR's exception text.
        pub fn call(&self, instance: &Instance, function: Function, results: &mut [u32]) -> Result<(), String> {
            if unsafe { wasm_runtime_call_wasm(self.0, function.0, 0, results.as_mut_ptr()) } {
                return Ok(());
            }
            let exception = unsafe { wasm_runtime_get_exception(instance.0) };
            if exception.is_null() {
                return Err("unknown trap".into());
            }
            Err(unsafe { CStr::from_ptr(exception) }.to_string_lossy().into_owned())
        }
    }

    impl Drop for ExecEnv {
        fn drop(&mut self) {
            unsafe { wasm_runtime_destroy_exec_env(self.0) };
        }
    }
}

#[cfg(not(test))]
pub use real::*;

/// Lightweight in-memory WAMR test double so `cargo test -p ferripak-core` verifies core lifecycle,
/// core options, analog, rumble, descriptors, reset and save states without linking `libiwasm.a`.
#[cfg(test)]
pub mod mock {
    use super::*;
    use std::sync::Mutex;

    pub type MockHandler = fn(&str, &mut [u32]) -> Result<(), String>;

    pub struct MockConfig {
        pub has_reset: bool,
        pub has_state: bool,
        pub handler: MockHandler,
    }

    pub static MOCK_CONFIG: Mutex<MockConfig> = Mutex::new(MockConfig {
        has_reset: true,
        has_state: true,
        handler: |name, results| {
            match name {
                "rustro_api_version" => results[0] = 1,
                "state_size" => results[0] = 64,
                "reset" | "state_save" | "state_load" => results[0] = 1,
                _ => {}
            }
            Ok(())
        },
    });
    pub static LAST_EXCEPTION: Mutex<Option<String>> = Mutex::new(None);
    pub static INSTANTIATIONS: Mutex<usize> = Mutex::new(0);

    pub fn raise(_env: *mut c_void, message: &str) {
        *LAST_EXCEPTION.lock().unwrap() = Some(message.to_string());
    }

    pub struct Runtime(());
    impl Runtime {
        pub fn start(_module: &'static CStr, _natives: *mut NativeSymbol, _count: usize) -> Result<Runtime, String> {
            Ok(Runtime(()))
        }
    }

    pub struct Module {
        bytes: Vec<u8>,
    }
    impl Module {
        pub fn load(bytes: Vec<u8>) -> Result<Module, String> {
            if bytes.is_empty() {
                return Err("empty module".into());
            }
            Ok(Module { bytes })
        }
        pub fn is_native(&self) -> bool {
            self.bytes.starts_with(b"AOT")
        }
    }

    pub struct Instance;
    impl Instance {
        pub fn new(_module: &Module, _stack: u32) -> Result<Instance, String> {
            *INSTANTIATIONS.lock().unwrap() += 1;
            Ok(Instance)
        }
        pub fn function(&self, name: &CStr, params: u32, results: u32) -> Result<Function, String> {
            self.optional_function(name, params, results)?
                .ok_or_else(|| format!("the game doesn't export {}", name.to_string_lossy()))
        }
        pub fn optional_function(&self, name: &CStr, _params: u32, _results: u32) -> Result<Option<Function>, String> {
            let cfg = MOCK_CONFIG.lock().unwrap();
            let s = name.to_str().unwrap();
            let exists = match s {
                "reset" => cfg.has_reset,
                "state_size" | "state_save" | "state_load" => cfg.has_state,
                _ => true,
            };
            Ok(exists.then_some(Function(Box::leak(s.to_string().into_boxed_str()))))
        }
    }

    #[derive(Clone, Copy)]
    pub struct Function(&'static str);

    pub struct ExecEnv;
    impl ExecEnv {
        pub fn new(_instance: &Instance, _stack: u32) -> Result<ExecEnv, String> {
            Ok(ExecEnv)
        }
        pub fn call(&self, _instance: &Instance, function: Function, results: &mut [u32]) -> Result<(), String> {
            *LAST_EXCEPTION.lock().unwrap() = None;
            let handler = MOCK_CONFIG.lock().unwrap().handler;
            handler(function.0, results)?;
            if let Some(exc) = LAST_EXCEPTION.lock().unwrap().take() {
                return Err(exc);
            }
            Ok(())
        }
    }
}

#[cfg(test)]
pub use mock::{ExecEnv, Function, Instance, Module, Runtime, raise};

