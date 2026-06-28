//! Minimal C ABI exported by `sdk.dll`.

use crate::diagnostics;
use crate::{LtsdkRuntime, LtsdkRuntimeOptions};
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub const LTSDK_LOADER_SDK_ABI_VERSION: u32 = 1;
pub const LTSDK_OK: i32 = 0;
pub const LTSDK_ERR_NULL: i32 = -1;
pub const LTSDK_ERR_ABI: i32 = -2;
pub const LTSDK_ERR_ALREADY_INITIALIZED: i32 = -3;
pub const LTSDK_ERR_NOT_INITIALIZED: i32 = -4;
pub const LTSDK_ERR_RUNTIME: i32 = -5;

pub type LoaderLogFn = unsafe extern "system" fn(context: *mut c_void, message_utf8: *const c_char);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LoaderSdkInit {
    pub version: u32,
    pub host_context: *mut c_void,
    pub debug_enabled: u32,
    pub game_root_utf8: *const c_char,
    pub plugin_root_utf8: *const c_char,
    pub session_stamp_utf8: *const c_char,
    pub log: Option<LoaderLogFn>,
}

impl Default for LoaderSdkInit {
    fn default() -> Self {
        Self {
            version: LTSDK_LOADER_SDK_ABI_VERSION,
            host_context: std::ptr::null_mut(),
            debug_enabled: 0,
            game_root_utf8: std::ptr::null(),
            plugin_root_utf8: std::ptr::null(),
            session_stamp_utf8: std::ptr::null(),
            log: None,
        }
    }
}

static RUNTIME: OnceLock<Mutex<Option<LtsdkRuntime>>> = OnceLock::new();

#[derive(Clone, Copy)]
struct LoaderLogSink {
    host_context: usize,
    log: Option<LoaderLogFn>,
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn ltsdk_core_initialize(init: *const LoaderSdkInit) -> i32 {
    let Some(init) = (unsafe { init.as_ref() }) else {
        return LTSDK_ERR_NULL;
    };
    if init.version != LTSDK_LOADER_SDK_ABI_VERSION {
        return LTSDK_ERR_ABI;
    }

    let cache_dir = cache_dir_from_init(init);
    init_file_log(init);
    diagnostics::write_log("ltsdk_core_initialize entered");
    let mod_root = string_from_c(init.plugin_root_utf8).map(PathBuf::from);
    match initialize_runtime(cache_dir, mod_root.as_deref()) {
        Ok(()) => {
            log_to_loader(init, "LTSDK-2.0 initialized");
            LTSDK_OK
        }
        Err(code) => code,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn oppw4_sdk_core_initialize(init: *const LoaderSdkInit) -> i32 {
    let Some(init) = (unsafe { init.as_ref() }) else {
        return LTSDK_ERR_NULL;
    };
    if init.version != LTSDK_LOADER_SDK_ABI_VERSION {
        return LTSDK_ERR_ABI;
    }

    let cache_dir = cache_dir_from_init(init);
    init_file_log(init);
    diagnostics::write_log("oppw4_sdk_core_initialize entered");
    let mod_root = string_from_c(init.game_root_utf8)
        .map(PathBuf::from)
        .map(|game_root| game_root.join("mods"));
    let log_sink = LoaderLogSink {
        host_context: init.host_context as usize,
        log: init.log,
    };

    match spawn_oppw4_boot(cache_dir, mod_root, log_sink) {
        Ok(()) => {
            diagnostics::write_log("oppw4_sdk_core_initialize scheduled boot thread");
            log_to_loader(init, "LTSDK-2.0 boot scheduled as OPPW4 sdk core");
            LTSDK_OK
        }
        Err(code) => code,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn ltsdk_core_is_initialized() -> i32 {
    let runtime = RUNTIME.get_or_init(|| Mutex::new(None));
    let Ok(guard) = runtime.lock() else {
        return LTSDK_ERR_RUNTIME;
    };
    i32::from(guard.is_some())
}

#[unsafe(no_mangle)]
pub extern "system" fn ltsdk_core_shutdown() -> i32 {
    let runtime = RUNTIME.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = runtime.lock() else {
        return LTSDK_ERR_RUNTIME;
    };
    let Some(runtime) = guard.take() else {
        return LTSDK_ERR_NOT_INITIALIZED;
    };
    match runtime.shutdown() {
        Ok(()) => LTSDK_OK,
        Err(_) => LTSDK_ERR_RUNTIME,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn ltsdk_core_load_mod_dir(mod_dir_utf8: *const c_char) -> i32 {
    let Some(mod_dir) = string_from_c(mod_dir_utf8) else {
        return LTSDK_ERR_NULL;
    };
    let runtime = RUNTIME.get_or_init(|| Mutex::new(None));
    let Ok(guard) = runtime.lock() else {
        return LTSDK_ERR_RUNTIME;
    };
    let Some(runtime) = guard.as_ref() else {
        return LTSDK_ERR_NOT_INITIALIZED;
    };
    match runtime.load_mod_dir(PathBuf::from(mod_dir)) {
        Ok(_) => LTSDK_OK,
        Err(error) => {
            eprintln!("LTSDK failed to load mod: {error}");
            LTSDK_ERR_RUNTIME
        }
    }
}

fn spawn_oppw4_boot(
    cache_dir: PathBuf,
    mod_root: Option<PathBuf>,
    _log_sink: LoaderLogSink,
) -> Result<(), i32> {
    std::thread::Builder::new()
        .name("ltsdk2-boot".to_string())
        .spawn(move || {
            let started = Instant::now();
            diagnostics::write_log(format!(
                "boot thread started cache_dir={} mod_root={}",
                cache_dir.display(),
                mod_root
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "<none>".to_string())
            ));
            match initialize_runtime(cache_dir, mod_root.as_deref()) {
                Ok(()) => {
                    diagnostics::write_log(format!(
                        "boot thread initialized elapsed_ms={}",
                        started.elapsed().as_millis()
                    ));
                }
                Err(code) => {
                    diagnostics::write_log(format!(
                        "boot thread failed code={code} elapsed_ms={}",
                        started.elapsed().as_millis()
                    ));
                }
            }
        })
        .map(|_| ())
        .map_err(|error| {
            eprintln!("LTSDK failed to spawn boot thread: {error}");
            LTSDK_ERR_RUNTIME
        })
}

fn initialize_runtime(cache_dir: PathBuf, mod_root: Option<&std::path::Path>) -> Result<(), i32> {
    let started = Instant::now();
    diagnostics::write_log("initialize_runtime start");
    let runtime_cell = RUNTIME.get_or_init(|| Mutex::new(None));
    {
        let Ok(guard) = runtime_cell.lock() else {
            return Err(LTSDK_ERR_RUNTIME);
        };
        if guard.is_some() {
            return Err(LTSDK_ERR_ALREADY_INITIALIZED);
        }
    }

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(cache_dir)).map_err(|error| {
        diagnostics::write_log(format!("initialize_runtime vm failed error={error}"));
        eprintln!("LTSDK failed to initialize: {error}");
        LTSDK_ERR_RUNTIME
    })?;
    diagnostics::write_log(format!(
        "initialize_runtime vm ready elapsed_ms={}",
        started.elapsed().as_millis()
    ));
    if let Some(mod_root) = mod_root {
        let load_started = Instant::now();
        diagnostics::write_log(format!(
            "initialize_runtime load mods root={}",
            mod_root.display()
        ));
        runtime.load_mods_from_root(mod_root).map_err(|error| {
            diagnostics::write_log(format!("initialize_runtime load mods failed error={error}"));
            eprintln!("LTSDK failed to load boot mods: {error}");
            LTSDK_ERR_RUNTIME
        })?;
        diagnostics::write_log(format!(
            "initialize_runtime load mods done elapsed_ms={}",
            load_started.elapsed().as_millis()
        ));
    }

    let Ok(mut guard) = runtime_cell.lock() else {
        return Err(LTSDK_ERR_RUNTIME);
    };
    if guard.is_some() {
        let _ = runtime.shutdown();
        return Err(LTSDK_ERR_ALREADY_INITIALIZED);
    }
    *guard = Some(runtime);
    diagnostics::write_log(format!(
        "initialize_runtime stored runtime elapsed_ms={}",
        started.elapsed().as_millis()
    ));
    Ok(())
}

fn init_file_log(init: &LoaderSdkInit) {
    let base = string_from_c(init.plugin_root_utf8)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("ltsdk-2.0"));
    diagnostics::init_log(base.join("ltsdk2.log"));
}

fn cache_dir_from_init(init: &LoaderSdkInit) -> PathBuf {
    let base = string_from_c(init.plugin_root_utf8)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("ltsdk-2.0"));
    base.join(".ltsdk-cache")
}

fn string_from_c(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned();
    Some(text)
}

fn log_to_loader(init: &LoaderSdkInit, message: &str) {
    log_to_sink(
        LoaderLogSink {
            host_context: init.host_context as usize,
            log: init.log,
        },
        message,
    );
}

fn log_to_sink(sink: LoaderLogSink, message: &str) {
    let Some(log) = sink.log else {
        return;
    };
    let Ok(message) = std::ffi::CString::new(message) else {
        return;
    };
    unsafe { log(sink.host_context as *mut c_void, message.as_ptr()) };
}

#[cfg(test)]
fn wait_until_initialized(timeout: std::time::Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if ltsdk_core_is_initialized() == 1 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::fs;
    use std::sync::Mutex;
    use std::time::Duration;
    use tempfile::tempdir;

    static FFI_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn default_loader_init_matches_abi() {
        let init = LoaderSdkInit::default();

        assert_eq!(init.version, LTSDK_LOADER_SDK_ABI_VERSION);
        assert!(init.game_root_utf8.is_null());
        assert!(init.plugin_root_utf8.is_null());
        assert!(init.session_stamp_utf8.is_null());
        assert!(init.log.is_none());
    }

    #[test]
    fn ffi_initialize_loads_plugin_root_mods_and_shutdown_clears_runtime() {
        let _guard = FFI_TEST_LOCK.lock().expect("ffi test lock");
        let temp = tempdir().expect("temp dir");
        let mod_dir = temp.path().join("mods").join("ffi_mod");
        fs::create_dir_all(&mod_dir).expect("create mod dir");
        fs::write(
            mod_dir.join("mod.toml"),
            "[mod]\nid = \"ffi_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("write manifest");
        fs::write(
            mod_dir.join("main.ts"),
            "const found = character.find({ id: \"zoro\" }).character;\nexport function tag() { return found.id; }\n",
        )
        .expect("write entry");
        let plugin_root = CString::new(temp.path().to_string_lossy().as_bytes()).expect("cstring");
        let init = LoaderSdkInit {
            plugin_root_utf8: plugin_root.as_ptr(),
            ..LoaderSdkInit::default()
        };

        let init_result = unsafe { ltsdk_core_initialize(&init) };
        let duplicate_result = unsafe { ltsdk_core_initialize(&init) };
        let shutdown_result = ltsdk_core_shutdown();

        assert_eq!(init_result, LTSDK_OK);
        assert_eq!(duplicate_result, LTSDK_ERR_ALREADY_INITIALIZED);
        assert_eq!(shutdown_result, LTSDK_OK);
    }

    #[test]
    fn oppw4_sdk_core_initialize_loads_game_root_mods() {
        let _guard = FFI_TEST_LOCK.lock().expect("ffi test lock");
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let plugin_root = temp.path().join("plugins").join("sdk");
        let mod_dir = game_root.join("mods").join("ffi_game_mod");
        fs::create_dir_all(&mod_dir).expect("create mod dir");
        fs::create_dir_all(&plugin_root).expect("create plugin dir");
        fs::write(
            mod_dir.join("mod.toml"),
            "[mod]\nid = \"ffi_game_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("write manifest");
        fs::write(
            mod_dir.join("main.ts"),
            "log.info({ message: character.find({ id: \"zoro\" }).character.id });\n",
        )
        .expect("write entry");
        let game_root = CString::new(game_root.to_string_lossy().as_bytes()).expect("cstring");
        let plugin_root = CString::new(plugin_root.to_string_lossy().as_bytes()).expect("cstring");
        let init = LoaderSdkInit {
            game_root_utf8: game_root.as_ptr(),
            plugin_root_utf8: plugin_root.as_ptr(),
            ..LoaderSdkInit::default()
        };

        let init_result = unsafe { oppw4_sdk_core_initialize(&init) };
        assert!(wait_until_initialized(Duration::from_secs(5)));
        let shutdown_result = ltsdk_core_shutdown();

        assert_eq!(init_result, LTSDK_OK);
        assert_eq!(shutdown_result, LTSDK_OK);
    }
}
