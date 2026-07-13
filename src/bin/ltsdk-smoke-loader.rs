use libloading::{Library, Symbol};
use ltsdk::ffi::{LTSDK_LOADER_SDK_ABI_VERSION, LoaderSdkInit, Oppw4ActiveCharacter};
use std::env;
use std::error::Error;
use std::ffi::{CString, c_char, c_void};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ltsdk::linkdata::Oppw4FileProvider;

type Initialize = unsafe extern "system" fn(*const LoaderSdkInit) -> i32;
type IsInitialized = unsafe extern "system" fn() -> i32;
type Shutdown = unsafe extern "system" fn() -> i32;

static LOADER_LOGS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn main() -> Result<(), Box<dyn Error>> {
    let dist_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist"));
    verify_package_layout(&dist_dir)?;
    let dll_path = dist_dir.join("plugins").join("sdk").join("sdk.dll");
    let log_path = dist_dir.join("plugins").join("sdk").join("ltsdk2.log");
    if log_path.exists() {
        fs::remove_file(&log_path)?;
    }
    let game_root = CString::new(dist_dir.to_string_lossy().as_bytes())?;
    let plugin_root = CString::new(
        dist_dir
            .join("plugins")
            .join("sdk")
            .to_string_lossy()
            .as_bytes(),
    )?;

    let library = unsafe { Library::new(&dll_path)? };
    let (init_code, ready, shutdown_code) = {
        let initialize: Symbol<Initialize> = unsafe { library.get(b"ltsdk_oppw4_initialize")? };
        let is_initialized: Symbol<IsInitialized> =
            unsafe { library.get(b"ltsdk_core_is_initialized")? };
        let shutdown: Symbol<Shutdown> = unsafe { library.get(b"ltsdk_core_shutdown")? };
        let init = LoaderSdkInit {
            version: LTSDK_LOADER_SDK_ABI_VERSION,
            game_root_utf8: game_root.as_ptr(),
            plugin_root_utf8: plugin_root.as_ptr(),
            log: Some(loader_log),
            register_file_provider: Some(register_file_provider),
            active_character: Some(active_character),
            ..LoaderSdkInit::default()
        };

        let init_code = unsafe { initialize(&init) };
        let ready = wait_until_initialized(&is_initialized, Duration::from_secs(10));
        let shutdown_code = unsafe { shutdown() };
        (init_code, ready, shutdown_code)
    };

    verify_boot_logs(&log_path)?;

    if init_code != 0 || !ready || shutdown_code != 0 {
        return Err(format!(
            "smoke loader failed: init={init_code}, ready={ready}, shutdown={shutdown_code}"
        )
        .into());
    }

    std::mem::forget(library);

    println!(
        "smoke loaded {} through oppw4 sdk core ABI and booted mods from {}",
        dll_path.display(),
        dist_dir.join("mods").display()
    );
    Ok(())
}

fn verify_package_layout(dist_dir: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let sdk_dir = dist_dir.join("plugins").join("sdk");
    require_file(&sdk_dir.join("sdk.dll"))?;
    require_file(&sdk_dir.join("plugin.toml"))?;
    require_file(&sdk_dir.join("oppw4-data").join("costumes.generated.json"))?;
    require_file(&sdk_dir.join("oppw4-data").join("name_hash_catalog.txt"))?;
    require_file(&dist_dir.join("generated").join("rustts.d.ts"))?;
    require_file(&dist_dir.join("generated").join("rustts.sdk.ts"))?;
    require_file(
        &dist_dir
            .join("mods")
            .join("whitebeard_moveset")
            .join("mod.toml"),
    )?;
    require_file(&dist_dir.join("mods").join("aura_zoro").join("mod.toml"))?;
    require_absent(&dist_dir.join("mods").join("big_mom_costume_patch"))?;

    let manifest = fs::read_to_string(sdk_dir.join("plugin.toml"))?;
    if !manifest.contains("entry = \"sdk.dll\"") {
        return Err("plugin.toml must point to sdk.dll".into());
    }
    Ok(())
}

fn verify_boot_logs(log_path: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let diagnostics = fs::read_to_string(log_path)?;
    require_text_contains(&diagnostics, "load mods done")?;
    require_text_contains(&diagnostics, "whitebeard replace accepted=true entry=80")?;

    let loader_logs = LOADER_LOGS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map_err(|_| "loader log capture lock poisoned")?;
    require_log_contains(&loader_logs, "LTSDK-2.0 OPPW4 runtime boot scheduled")?;
    Ok(())
}

fn require_text_contains(text: &str, needle: &str) -> Result<(), Box<dyn Error>> {
    if text.contains(needle) {
        Ok(())
    } else {
        Err(format!("smoke loader did not observe diagnostics log: {needle}").into())
    }
}

fn require_log_contains(logs: &[String], needle: &str) -> Result<(), Box<dyn Error>> {
    if logs.iter().any(|line| line.contains(needle)) {
        Ok(())
    } else {
        Err(format!("smoke loader did not observe loader callback log: {needle}").into())
    }
}
fn require_absent(path: &std::path::Path) -> Result<(), Box<dyn Error>> {
    if path.exists() {
        Err(format!("unexpected packaged path: {}", path.display()).into())
    } else {
        Ok(())
    }
}
fn require_file(path: &std::path::Path) -> Result<(), Box<dyn Error>> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("missing packaged file: {}", path.display()).into())
    }
}
fn wait_until_initialized(is_initialized: &Symbol<IsInitialized>, timeout: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if unsafe { is_initialized() } == 1 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

unsafe extern "system" fn register_file_provider(
    _context: *mut c_void,
    provider: *const Oppw4FileProvider,
) -> i32 {
    if provider.is_null() {
        return -1;
    }
    println!("[loader] virtual file provider registered");
    0
}

unsafe extern "system" fn loader_log(_context: *mut c_void, message_utf8: *const c_char) {
    if message_utf8.is_null() {
        return;
    }
    let message = unsafe { std::ffi::CStr::from_ptr(message_utf8) }
        .to_string_lossy()
        .into_owned();
    println!("[loader] {message}");
    if let Ok(mut logs) = LOADER_LOGS.get_or_init(|| Mutex::new(Vec::new())).lock() {
        logs.push(message);
    }
}

unsafe extern "system" fn active_character(
    _context: *mut c_void,
    out: *mut Oppw4ActiveCharacter,
) -> i32 {
    if out.is_null() {
        return -1;
    }
    unsafe {
        *out = Oppw4ActiveCharacter {
            runtime_id: 12,
            local_player: 0,
            sequence: 1,
            ..Oppw4ActiveCharacter::default()
        };
    }
    0
}
