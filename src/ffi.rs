//! Minimal C ABI exported by `sdk.dll`.

use crate::diagnostics;
use crate::discovery::ModDiscovery;
use crate::game::{self, GameContext};
use crate::linkdata::HostRegisterFileProviderFn;
use crate::{LtsdkRuntime, LtsdkRuntimeOptions};
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const LTSDK_LOADER_SDK_ABI_VERSION: u32 = 2;
pub const LTSDK_OK: i32 = 0;
pub const LTSDK_ERR_NULL: i32 = -1;
pub const LTSDK_ERR_ABI: i32 = -2;
pub const LTSDK_ERR_ALREADY_INITIALIZED: i32 = -3;
pub const LTSDK_ERR_NOT_INITIALIZED: i32 = -4;
pub const LTSDK_ERR_RUNTIME: i32 = -5;
pub const LTSDK_ERR_CONFIG: i32 = -6;

pub type LoaderLogFn = unsafe extern "system" fn(context: *mut c_void, message_utf8: *const c_char);
pub type HostModuleBaseFn = unsafe extern "system" fn(host_context: *mut c_void) -> usize;
pub type HostReadMemoryFn = unsafe extern "system" fn(
    host_context: *mut c_void,
    address: usize,
    out: *mut u8,
    len: usize,
) -> i32;
pub type HostWriteMemoryFn = unsafe extern "system" fn(
    host_context: *mut c_void,
    address: usize,
    bytes: *const u8,
    len: usize,
) -> i32;
pub type HostScanMemoryFn = unsafe extern "system" fn(
    host_context: *mut c_void,
    pattern: *const u8,
    mask: *const u8,
    len: usize,
) -> usize;
pub type HostGameStatusFn =
    unsafe extern "system" fn(host_context: *mut c_void, out_status: *mut Oppw4GameStatus) -> i32;
pub type HostActiveCharacterFn =
    unsafe extern "system" fn(host_context: *mut c_void, out: *mut Oppw4ActiveCharacter) -> i32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Oppw4GameStatus {
    pub phase: u32,
    pub flags: u32,
    pub observed_file_opens: u32,
    pub seconds_since_host_start: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Oppw4ActiveCharacter {
    pub runtime_id: u16,
    pub alt_id: u16,
    pub flags: u32,
    pub local_player: usize,
    pub fx_owner: usize,
    pub source: usize,
    pub sequence: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LoaderSdkInit {
    pub version: u32,
    /// Size in bytes of the structure supplied by the loader.
    ///
    /// This lets newer DLLs reject an older/truncated ABI before reading optional fields.
    pub struct_size: u32,
    pub host_context: *mut c_void,
    pub debug_enabled: u32,
    pub game_root_utf8: *const c_char,
    pub plugin_root_utf8: *const c_char,
    pub session_stamp_utf8: *const c_char,
    pub log: Option<LoaderLogFn>,
    pub module_base: Option<HostModuleBaseFn>,
    pub read_memory: Option<HostReadMemoryFn>,
    pub write_memory: Option<HostWriteMemoryFn>,
    pub scan_memory: Option<HostScanMemoryFn>,
    pub register_file_provider: Option<HostRegisterFileProviderFn>,
    pub game_status: Option<HostGameStatusFn>,
    pub active_character: Option<HostActiveCharacterFn>,
}

impl Default for LoaderSdkInit {
    fn default() -> Self {
        Self {
            version: LTSDK_LOADER_SDK_ABI_VERSION,
            struct_size: std::mem::size_of::<Self>() as u32,
            host_context: std::ptr::null_mut(),
            debug_enabled: 0,
            game_root_utf8: std::ptr::null(),
            plugin_root_utf8: std::ptr::null(),
            session_stamp_utf8: std::ptr::null(),
            log: None,
            module_base: None,
            read_memory: None,
            write_memory: None,
            scan_memory: None,
            register_file_provider: None,
            game_status: None,
            active_character: None,
        }
    }
}

static RUNTIME: OnceLock<Mutex<Option<LtsdkRuntime>>> = OnceLock::new();
static OPPW4_RUNTIME_BOOT: OnceLock<(Mutex<Oppw4RuntimeBootState>, Condvar)> = OnceLock::new();
static EVENT_PUMP_RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Oppw4RuntimeBootState {
    Idle,
    Running,
    Ready,
    Failed(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NightlyStartupPlan {
    install_result_hook: bool,
    install_rewards_hook: bool,
    start_overlay_backend: bool,
    poll_mission: bool,
    poll_difficulty: bool,
    poll_rank: bool,
    poll_rewards: bool,
    poll_overlay: bool,
    refresh_mission_state: bool,
}

impl NightlyStartupPlan {
    fn from_features(features: &crate::nightly::NightlyFeatures) -> Self {
        Self {
            install_result_hook: features.enabled("rank"),
            install_rewards_hook: features.enabled("rewards"),
            start_overlay_backend: features.enabled("overlay"),
            poll_mission: features.enabled("mission"),
            poll_difficulty: features.enabled("difficulty"),
            poll_rank: features.enabled("rank"),
            poll_rewards: features.enabled("rewards"),
            poll_overlay: features.enabled("overlay"),
            refresh_mission_state: features.enabled("mission")
                || features.enabled("difficulty")
                || features.enabled("rank"),
        }
    }
}

#[derive(Clone, Copy)]
struct LoaderLogSink {
    host_context: usize,
    log: Option<LoaderLogFn>,
}

#[unsafe(no_mangle)]
/// Initializes LTSDK from a generic loader context.
///
/// # Safety
///
/// `init` must point to a valid [`LoaderSdkInit`] for the duration of this call.
pub unsafe extern "system" fn ltsdk_core_initialize(init: *const LoaderSdkInit) -> i32 {
    let init = match unsafe { checked_init(init) } {
        Ok(init) => init,
        Err(code) => return code,
    };

    let cache_dir = cache_dir_from_init(&init);
    init_file_log(&init);
    diagnostics::info("ffi", "ltsdk_core_initialize entered");
    let mod_root = string_from_c(init.plugin_root_utf8).map(PathBuf::from);
    set_game_context(&init, mod_root.clone());
    match initialize_ltsdk_runtime(
        cache_dir,
        mod_root.as_deref(),
        crate::nightly::NightlyFeatures::all_enabled(),
    ) {
        Ok(()) => {
            log_to_loader(&init, "LTSDK-2.0 initialized");
            LTSDK_OK
        }
        Err(code) => code,
    }
}

#[unsafe(no_mangle)]
/// Initializes LTSDK for OPPW4 from a loader context.
///
/// # Safety
///
/// `init` must point to a valid [`LoaderSdkInit`] for the duration of this call.
pub unsafe extern "system" fn ltsdk_oppw4_initialize(init: *const LoaderSdkInit) -> i32 {
    let init = match unsafe { checked_init(init) } {
        Ok(init) => init,
        Err(code) => return code,
    };

    let cache_dir = cache_dir_from_init(&init);
    init_file_log(&init);
    diagnostics::info("ffi", "ltsdk_oppw4_initialize entered");
    let plugin_root = string_from_c(init.plugin_root_utf8).map(PathBuf::from);
    let nightly = match plugin_root
        .as_ref()
        .map(|root| crate::nightly::NightlyFeatures::load_or_create(root.join("config.toml")))
        .transpose()
    {
        Ok(Some(features)) => features,
        Ok(None) => crate::nightly::NightlyFeatures::all_disabled(),
        Err(error) => {
            diagnostics::error("nightly", error.to_string());
            return LTSDK_ERR_CONFIG;
        }
    };
    let startup = NightlyStartupPlan::from_features(&nightly);
    log_nightly_features(&nightly);
    let mod_root = string_from_c(init.game_root_utf8)
        .map(PathBuf::from)
        .map(|game_root| game_root.join("mods"));
    set_game_context(&init, mod_root.clone());
    initialize_linkdata(&init);
    initialize_rdb(&init);
    if startup.start_overlay_backend {
        crate::overlay::enable_debug();
    }
    if startup.install_result_hook {
        crate::result::install_hook();
    }
    if startup.install_rewards_hook {
        crate::rewards::install_hook();
    }
    crate::active_character::start();
    if startup.start_overlay_backend {
        crate::overlay::start_backend();
    }
    let log_sink = LoaderLogSink {
        host_context: init.host_context as usize,
        log: init.log,
    };

    match start_oppw4_runtime_boot(cache_dir, mod_root, log_sink, nightly) {
        Ok(()) => {
            diagnostics::info("ffi", "ltsdk_oppw4_initialize scheduled runtime boot");
            log_to_loader(&init, "LTSDK-2.0 OPPW4 runtime boot scheduled");
            LTSDK_OK
        }
        Err(code) => code,
    }
}

fn log_nightly_features(features: &crate::nightly::NightlyFeatures) {
    for feature in crate::nightly::known_nightly_features() {
        let enabled = features.enabled(feature);
        diagnostics::info(
            "nightly",
            format!(
                "feature={feature} {} contracts={} runtime={}",
                if enabled { "enabled" } else { "disabled" },
                if enabled { "registered" } else { "skipped" },
                if enabled { "started" } else { "skipped" },
            ),
        );
    }
}

#[unsafe(no_mangle)]
/// Compatibility export for [`ltsdk_oppw4_initialize`].
///
/// # Safety
///
/// `init` must point to a valid [`LoaderSdkInit`] for the duration of this call.
pub unsafe extern "system" fn oppw4_sdk_core_initialize(init: *const LoaderSdkInit) -> i32 {
    unsafe { ltsdk_oppw4_initialize(init) }
}

/// Validates the ABI header before turning an untrusted FFI pointer into a Rust reference.
///
/// # Safety
///
/// `init` must point to at least the `version` and `struct_size` header fields. When the header
/// declares the current structure size, it must point to a valid [`LoaderSdkInit`].
unsafe fn checked_init(init: *const LoaderSdkInit) -> Result<LoaderSdkInit, i32> {
    if init.is_null() {
        return Err(LTSDK_ERR_NULL);
    }
    let version = unsafe { std::ptr::addr_of!((*init).version).read_unaligned() };
    if version != LTSDK_LOADER_SDK_ABI_VERSION {
        return Err(LTSDK_ERR_ABI);
    }
    let struct_size = unsafe { std::ptr::addr_of!((*init).struct_size).read_unaligned() };
    if (struct_size as usize) < std::mem::size_of::<LoaderSdkInit>() {
        return Err(LTSDK_ERR_ABI);
    }
    Ok(unsafe { init.read() })
}
fn set_game_context(init: &LoaderSdkInit, mod_root: Option<PathBuf>) {
    let game_root = string_from_c(init.game_root_utf8).map(PathBuf::from);
    let plugin_root = string_from_c(init.plugin_root_utf8).map(PathBuf::from);
    game::set_context(GameContext {
        game_root,
        mods_root: mod_root,
        plugin_root,
        payload_roots: Vec::new(),
        payload_archives: Vec::new(),
        host_context: init.host_context as usize,
        module_base: init.module_base,
        read_memory: init.read_memory,
        write_memory: init.write_memory,
        scan_memory: init.scan_memory,
        game_status: init.game_status,
        active_character: init.active_character,
    });
}

fn initialize_linkdata(init: &LoaderSdkInit) {
    let Some(game_root) = string_from_c(init.game_root_utf8).map(PathBuf::from) else {
        diagnostics::warn("ffi", "linkdata backend skipped: game root missing");
        return;
    };
    crate::linkdata::initialize(game_root);
    let Some(register) = init.register_file_provider else {
        diagnostics::warn(
            "ffi",
            "linkdata provider skipped: register_file_provider missing",
        );
        return;
    };
    if let Err(error) = unsafe { crate::linkdata::register_provider(init.host_context, register) } {
        diagnostics::error(
            "ffi",
            format!("linkdata provider registration failed: {error}"),
        );
    }
}

fn initialize_rdb(init: &LoaderSdkInit) {
    let Some(game_root) = string_from_c(init.game_root_utf8).map(PathBuf::from) else {
        diagnostics::warn("ffi", "rdb backend skipped: game root missing");
        return;
    };
    crate::rdb::initialize(game_root);
    let Some(register) = init.register_file_provider else {
        diagnostics::warn(
            "ffi",
            "rdb provider skipped: register_file_provider missing",
        );
        return;
    };
    if let Err(error) = unsafe { crate::rdb::register_provider(init.host_context, register) } {
        diagnostics::error("ffi", format!("rdb provider registration failed: {error}"));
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
        Ok(()) => {
            reset_oppw4_runtime_boot_state();
            LTSDK_OK
        }
        Err(_) => LTSDK_ERR_RUNTIME,
    }
}

#[unsafe(no_mangle)]
/// Loads one LTSDK mod directory.
///
/// # Safety
///
/// `mod_dir_utf8` must point to a valid, NUL-terminated UTF-8 string for the duration
/// of this call.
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

fn start_oppw4_runtime_boot(
    cache_dir: PathBuf,
    mod_root: Option<PathBuf>,
    _log_sink: LoaderLogSink,
    nightly: crate::nightly::NightlyFeatures,
) -> Result<(), i32> {
    mark_oppw4_runtime_boot_running()?;
    std::thread::Builder::new()
        .name("ltsdk2-boot".to_string())
        .spawn(move || {
            let started = Instant::now();
            diagnostics::info(
                "boot",
                format!(
                    "runtime boot started cache_dir={} mod_root={}",
                    cache_dir.display(),
                    mod_root
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "<none>".to_string())
                ),
            );
            let result = initialize_ltsdk_runtime(cache_dir, mod_root.as_deref(), nightly);
            match result {
                Ok(()) => {
                    diagnostics::info(
                        "boot",
                        format!(
                            "runtime boot initialized duration_ms={}",
                            started.elapsed().as_millis()
                        ),
                    );
                }
                Err(code) => {
                    diagnostics::error(
                        "boot",
                        format!(
                            "runtime boot failed code={code} duration_ms={}",
                            started.elapsed().as_millis()
                        ),
                    );
                }
            }
            finish_oppw4_runtime_boot(result);
        })
        .map(|_| ())
        .map_err(|error| {
            finish_oppw4_runtime_boot(Err(LTSDK_ERR_RUNTIME));
            eprintln!("LTSDK failed to spawn boot thread: {error}");
            LTSDK_ERR_RUNTIME
        })
}

pub(crate) fn wait_for_oppw4_runtime_ready() -> Result<(), i32> {
    let Some((lock, cvar)) = OPPW4_RUNTIME_BOOT.get() else {
        return Ok(());
    };
    let mut guard = lock.lock().map_err(|_| LTSDK_ERR_RUNTIME)?;
    let mut logged_wait = false;
    loop {
        match *guard {
            Oppw4RuntimeBootState::Idle | Oppw4RuntimeBootState::Ready => return Ok(()),
            Oppw4RuntimeBootState::Failed(code) => return Err(code),
            Oppw4RuntimeBootState::Running => {
                if !logged_wait {
                    diagnostics::info("provider", "waiting for OPPW4 runtime boot");
                    logged_wait = true;
                }
                guard = cvar.wait(guard).map_err(|_| LTSDK_ERR_RUNTIME)?;
            }
        }
    }
}

fn mark_oppw4_runtime_boot_running() -> Result<(), i32> {
    let (lock, _) = OPPW4_RUNTIME_BOOT
        .get_or_init(|| (Mutex::new(Oppw4RuntimeBootState::Idle), Condvar::new()));
    let mut guard = lock.lock().map_err(|_| LTSDK_ERR_RUNTIME)?;
    match *guard {
        Oppw4RuntimeBootState::Running => Err(LTSDK_ERR_ALREADY_INITIALIZED),
        _ => {
            *guard = Oppw4RuntimeBootState::Running;
            Ok(())
        }
    }
}

fn finish_oppw4_runtime_boot(result: Result<(), i32>) {
    let (lock, cvar) = OPPW4_RUNTIME_BOOT
        .get_or_init(|| (Mutex::new(Oppw4RuntimeBootState::Idle), Condvar::new()));
    if let Ok(mut guard) = lock.lock() {
        *guard = match result {
            Ok(()) => Oppw4RuntimeBootState::Ready,
            Err(code) => Oppw4RuntimeBootState::Failed(code),
        };
        cvar.notify_all();
    }
}

fn reset_oppw4_runtime_boot_state() {
    if let Some((lock, cvar)) = OPPW4_RUNTIME_BOOT.get()
        && let Ok(mut guard) = lock.lock()
    {
        *guard = Oppw4RuntimeBootState::Idle;
        cvar.notify_all();
    }
}
fn initialize_ltsdk_runtime(
    cache_dir: PathBuf,
    mod_root: Option<&std::path::Path>,
    nightly: crate::nightly::NightlyFeatures,
) -> Result<(), i32> {
    let started = Instant::now();
    diagnostics::info("runtime", "initialize start");
    let runtime_cell = RUNTIME.get_or_init(|| Mutex::new(None));
    {
        let Ok(guard) = runtime_cell.lock() else {
            return Err(LTSDK_ERR_RUNTIME);
        };
        if guard.is_some() {
            return Err(LTSDK_ERR_ALREADY_INITIALIZED);
        }
    }

    let discovered = if let Some(mod_root) = mod_root {
        let discovery_started = Instant::now();
        let discovered = ModDiscovery::new(mod_root, cache_dir.join("discovery"))
            .discover()
            .map_err(|error| {
                diagnostics::error("runtime", format!("discovery failed error={error}"));
                eprintln!("LTSDK failed to discover boot mods: {error}");
                LTSDK_ERR_RUNTIME
            })?;
        diagnostics::info(
            "runtime",
            format!(
                "discovery prepared scripts={} project_mods={} generated_scripts={} payload_roots={} payload_archives={} duration_ms={}",
                discovered.script_count(),
                discovered.project_count(),
                discovered.generated_script_count(),
                discovered.payload_roots.len(),
                discovered.payload_archives.len(),
                discovery_started.elapsed().as_millis(),
            ),
        );
        Some(discovered)
    } else {
        None
    };

    let options = discovered
        .as_ref()
        .map_or_else(
            || LtsdkRuntimeOptions::new(&cache_dir),
            |discovered| LtsdkRuntimeOptions::new(&cache_dir).with_discovery_capacity(discovered),
        )
        .with_nightly_features(nightly.clone());
    diagnostics::info(
        "runtime",
        format!(
            "vm capacity worker_threads={} max_scripts_per_worker={}",
            options.worker_threads, options.max_scripts_per_worker
        ),
    );
    let runtime = LtsdkRuntime::new(options).map_err(|error| {
        diagnostics::error("runtime", format!("vm init failed error={error}"));
        eprintln!("LTSDK failed to initialize: {error}");
        LTSDK_ERR_RUNTIME
    })?;
    diagnostics::info(
        "runtime",
        format!("vm ready duration_ms={}", started.elapsed().as_millis()),
    );
    runtime.log_stats_summary("runtime", "vm_ready");
    if let Some(discovered) = discovered {
        let load_started = Instant::now();
        diagnostics::info("runtime", "load discovered mods start");
        runtime.load_discovered_mods(discovered).map_err(|error| {
            diagnostics::error("runtime", format!("load mods failed error={error}"));
            eprintln!("LTSDK failed to load boot mods: {error}");
            LTSDK_ERR_RUNTIME
        })?;
        diagnostics::info(
            "runtime",
            format!(
                "load mods done duration_ms={}",
                load_started.elapsed().as_millis()
            ),
        );
        runtime.log_stats_summary("runtime", "load_mods_done");
    }

    let Ok(mut guard) = runtime_cell.lock() else {
        return Err(LTSDK_ERR_RUNTIME);
    };
    if guard.is_some() {
        let _ = runtime.shutdown();
        return Err(LTSDK_ERR_ALREADY_INITIALIZED);
    }
    *guard = Some(runtime);
    diagnostics::info(
        "runtime",
        format!(
            "stored runtime duration_ms={}",
            started.elapsed().as_millis()
        ),
    );
    spawn_event_pump(nightly);
    Ok(())
}

fn spawn_event_pump(nightly: crate::nightly::NightlyFeatures) {
    if EVENT_PUMP_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    if let Err(error) = std::thread::Builder::new()
        .name("ltsdk2-events".to_string())
        .spawn(move || event_pump(nightly))
    {
        EVENT_PUMP_RUNNING.store(false, Ordering::SeqCst);
        diagnostics::error("events", format!("event pump spawn failed: {error}"));
    }
}

fn event_pump(nightly: crate::nightly::NightlyFeatures) {
    use crate::contracts::{
        DifficultyChangedPayload, GameTickPayload, MissionEndPayload, MissionStartPayload,
        PlayerCharacterChangedPayload, RankResultPayload, RewardsGrantedPayload,
    };
    use crate::mission::MissionTransition;

    let mut frame = 0u64;
    let mut previous_character_id: Option<String> = None;
    let mut previous_sequence = 0u64;
    let mut last_tick = Instant::now();
    let mut no_active_frames = 0u64;
    let mut last_stats_frame = 0u64;
    let mut mission_refresh_failures = 0u64;
    let startup = NightlyStartupPlan::from_features(&nightly);

    loop {
        std::thread::sleep(Duration::from_millis(16));
        let delta = last_tick.elapsed();
        last_tick = Instant::now();
        frame = frame.saturating_add(1);

        let runtime_cell = RUNTIME.get_or_init(|| Mutex::new(None));
        let Ok(guard) = runtime_cell.lock() else {
            diagnostics::error("events", "event pump stopped: runtime lock poisoned");
            EVENT_PUMP_RUNNING.store(false, Ordering::SeqCst);
            return;
        };
        let Some(runtime) = guard.as_ref() else {
            diagnostics::warn("events", "event pump stopped: runtime missing");
            EVENT_PUMP_RUNNING.store(false, Ordering::SeqCst);
            return;
        };

        if let Err(error) = runtime.emit_game_tick(&GameTickPayload {
            frame,
            delta_seconds: delta.as_secs_f32(),
        }) {
            diagnostics::warn("events", format!("game.tick emit failed: {error}"));
        }
        if frame == 1 || frame.saturating_sub(last_stats_frame) >= 300 {
            runtime.log_stats_summary("runtime", "event_pump");
            last_stats_frame = frame;
        }
        if startup.poll_overlay && (frame == 1 || frame.is_multiple_of(30)) {
            let summary = runtime
                .stats()
                .map(|stats| {
                    format!(
                        "scripts={} active={} workers={} cache={}",
                        stats.loaded_scripts,
                        stats.memory.active_scripts,
                        stats.worker_count,
                        stats.cache_entries
                    )
                })
                .unwrap_or_else(|error| format!("unavailable: {error}"));
            crate::overlay::update_debug_tab(frame, summary);
        }
        if startup.poll_overlay {
            for action in crate::overlay::drain_actions() {
                if let Err(error) = runtime.emit_overlay_action(&action) {
                    diagnostics::warn("events", format!("overlay.action emit failed: {error}"));
                }
            }
        }

        let mission_transitions = if startup.refresh_mission_state {
            match crate::mission::refresh_from_game() {
                Ok(transitions) => {
                    mission_refresh_failures = 0;
                    transitions
                }
                Err(error) => {
                    mission_refresh_failures = mission_refresh_failures.saturating_add(1);
                    if mission_refresh_failures == 1 || mission_refresh_failures.is_multiple_of(300)
                    {
                        diagnostics::warn(
                            "mission",
                            format!(
                                "mission refresh failed count={mission_refresh_failures}: {error}"
                            ),
                        );
                    }
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        for transition in mission_transitions {
            match transition {
                MissionTransition::Started(mission) => {
                    if startup.poll_rank {
                        crate::rank::begin_mission(mission.clone());
                    }
                    if !startup.poll_mission {
                        continue;
                    }
                    diagnostics::info(
                        "events",
                        format!(
                            "mission.start emit id={} runtime_id={} mode={:?} difficulty={:?} sequence={}",
                            mission.id,
                            mission.runtime_id,
                            mission.mode,
                            mission.difficulty,
                            mission.sequence
                        ),
                    );
                    if let Err(error) = runtime.emit_mission_start(&MissionStartPayload { mission })
                    {
                        diagnostics::warn("events", format!("mission.start emit failed: {error}"));
                    }
                }
                MissionTransition::DifficultyChanged {
                    mission,
                    previous,
                    current,
                } => {
                    if !startup.poll_difficulty {
                        continue;
                    }
                    diagnostics::info(
                        "events",
                        format!(
                            "difficulty.changed emit mission={} previous={previous:?} current={current:?} sequence={}",
                            mission.id, mission.sequence
                        ),
                    );
                    if let Err(error) = runtime.emit_difficulty_changed(&DifficultyChangedPayload {
                        mission,
                        previous,
                        current,
                    }) {
                        diagnostics::warn(
                            "events",
                            format!("difficulty.changed emit failed: {error}"),
                        );
                    }
                }
                MissionTransition::Ended(mission) => {
                    if startup.poll_rank {
                        crate::rank::end_mission(mission.sequence);
                    }
                    if !startup.poll_mission {
                        continue;
                    }
                    diagnostics::info(
                        "events",
                        format!(
                            "mission.end emit id={} runtime_id={} sequence={}",
                            mission.id, mission.runtime_id, mission.sequence
                        ),
                    );
                    if let Err(error) = runtime.emit_mission_end(&MissionEndPayload { mission }) {
                        diagnostics::warn("events", format!("mission.end emit failed: {error}"));
                    }
                }
            }
        }

        if startup.poll_rank {
            for raw in crate::result::drain_pending() {
                let payload = RankResultPayload {
                    result: crate::result::snapshot(raw),
                };
                diagnostics::info(
                    "events",
                    format!(
                        "rank.result emit mission={} final_slot={}",
                        payload.result.mission_runtime_id, payload.result.final_grade.raw_slot
                    ),
                );
                if let Err(error) = runtime.emit_rank_result(&payload) {
                    diagnostics::warn("events", format!("rank.result emit failed: {error}"));
                }
            }
        }

        if startup.poll_rewards {
            for rewards in crate::rewards::drain_pending() {
                let payload = RewardsGrantedPayload { rewards };
                diagnostics::info(
                    "events",
                    format!(
                        "rewards.granted emit rank_slot={} berry={}",
                        payload.rewards.rank.raw_slot,
                        payload
                            .rewards
                            .berry
                            .map_or_else(|| "none".to_string(), |value| value.to_string())
                    ),
                );
                if let Err(error) = runtime.emit_rewards_granted(&payload) {
                    diagnostics::warn("events", format!("rewards.granted emit failed: {error}"));
                }
            }
        }

        if let Some(active) = game::active_character() {
            no_active_frames = 0;
            let runtime_id = u32::from(active.runtime_id);
            let current_character_id =
                crate::data::find_character_by_runtime_id(runtime_id).map(|character| character.id);
            if active.sequence != previous_sequence || current_character_id != previous_character_id
            {
                if let Some(current_character_id) = current_character_id.clone() {
                    let payload = PlayerCharacterChangedPayload {
                        id: current_character_id.clone(),
                        previous_character_id: previous_character_id.clone(),
                        current_character_id,
                        slot: active.local_player.try_into().unwrap_or(u8::MAX),
                    };
                    diagnostics::info(
                        "events",
                        format!(
                            "player.characterChanged emit id={} previous={} slot={} runtime_id={} sequence={}",
                            payload.current_character_id,
                            payload.previous_character_id.as_deref().unwrap_or("none"),
                            payload.slot,
                            runtime_id,
                            active.sequence
                        ),
                    );
                    if let Err(error) = runtime.emit_player_character_changed(&payload) {
                        diagnostics::warn(
                            "events",
                            format!("player.characterChanged emit failed: {error}"),
                        );
                    }
                }
                previous_sequence = active.sequence;
                previous_character_id = current_character_id;
            }
        } else {
            no_active_frames = no_active_frames.saturating_add(1);
            if no_active_frames == 1 || no_active_frames.is_multiple_of(300) {
                diagnostics::warn(
                    "events",
                    format!("active character provider returned none frames={no_active_frames}"),
                );
            }
        }
    }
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
    use std::time::Duration;
    use tempfile::tempdir;

    #[test]
    fn disabled_startup_plan_runs_no_nightly_integrations() {
        let plan =
            NightlyStartupPlan::from_features(&crate::nightly::NightlyFeatures::all_disabled());

        assert!(!plan.install_result_hook);
        assert!(!plan.install_rewards_hook);
        assert!(!plan.start_overlay_backend);
        assert!(!plan.poll_mission);
        assert!(!plan.poll_difficulty);
        assert!(!plan.poll_rank);
        assert!(!plan.poll_rewards);
        assert!(!plan.poll_overlay);
        assert!(!plan.refresh_mission_state);
    }

    #[test]
    fn rank_feature_refreshes_mission_state_without_enabling_mission_callbacks() {
        let temp = tempdir().expect("temp dir");
        let path = temp.path().join("config.toml");
        fs::write(&path, "[nightly]\nrank_enable = true\n").expect("write config");
        let features = crate::nightly::NightlyFeatures::load_or_create(path).expect("load config");

        let plan = NightlyStartupPlan::from_features(&features);

        assert!(plan.refresh_mission_state);
        assert!(plan.poll_rank);
        assert!(!plan.poll_mission);
    }

    #[test]
    fn default_loader_init_matches_abi() {
        let init = LoaderSdkInit::default();

        assert_eq!(init.version, LTSDK_LOADER_SDK_ABI_VERSION);
        assert_eq!(
            init.struct_size as usize,
            std::mem::size_of::<LoaderSdkInit>()
        );
        assert!(init.game_root_utf8.is_null());
        assert!(init.plugin_root_utf8.is_null());
        assert!(init.session_stamp_utf8.is_null());
        assert!(init.log.is_none());
    }

    #[test]
    fn init_rejects_an_incompatible_abi_header() {
        let init = LoaderSdkInit {
            struct_size: (std::mem::size_of::<LoaderSdkInit>() - 1) as u32,
            ..LoaderSdkInit::default()
        };

        assert_eq!(unsafe { ltsdk_core_initialize(&init) }, LTSDK_ERR_ABI);
        let init = LoaderSdkInit {
            version: LTSDK_LOADER_SDK_ABI_VERSION - 1,
            ..LoaderSdkInit::default()
        };
        assert_eq!(unsafe { ltsdk_core_initialize(&init) }, LTSDK_ERR_ABI);
    }

    #[test]
    fn ffi_initialize_loads_plugin_root_mods_and_shutdown_clears_runtime() {
        let _guard = crate::game::test_context_lock();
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
            "import { character } from \"oppw4\";\nconst found = character.find({ id: \"zoro\" }).character;\nexport function tag() { return found.id; }\n",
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
    fn ltsdk_oppw4_initialize_registers_file_providers() {
        let _guard = crate::game::test_context_lock();
        unsafe extern "system" fn register_file_provider(
            host_context: *mut c_void,
            provider: *const crate::linkdata::Oppw4FileProvider,
        ) -> i32 {
            if host_context.is_null() || provider.is_null() {
                return -1;
            }
            let provider = unsafe { &*provider };
            if provider.plugin_id.is_null() {
                return -2;
            }
            let plugin_id = unsafe { std::ffi::CStr::from_ptr(provider.plugin_id) }
                .to_string_lossy()
                .into_owned();
            let registrations = unsafe { &*(host_context as *const Mutex<Vec<String>>) };
            registrations
                .lock()
                .expect("registrations lock")
                .push(plugin_id);
            0
        }

        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let plugin_root = temp.path().join("plugins").join("sdk");
        fs::create_dir_all(game_root.join("mods")).expect("mods root");
        fs::create_dir_all(&plugin_root).expect("plugin root");
        let game_root = CString::new(game_root.to_string_lossy().as_bytes()).expect("cstring");
        let plugin_root = CString::new(plugin_root.to_string_lossy().as_bytes()).expect("cstring");
        let registrations = Mutex::new(Vec::new());
        let init = LoaderSdkInit {
            host_context: (&registrations as *const Mutex<Vec<String>>) as *mut c_void,
            game_root_utf8: game_root.as_ptr(),
            plugin_root_utf8: plugin_root.as_ptr(),
            register_file_provider: Some(register_file_provider),
            ..LoaderSdkInit::default()
        };

        let init_result = unsafe { ltsdk_oppw4_initialize(&init) };
        assert!(wait_until_initialized(Duration::from_secs(5)));
        let shutdown_result = ltsdk_core_shutdown();
        let mut plugin_ids = registrations.lock().expect("registrations lock").clone();
        plugin_ids.sort();

        assert_eq!(init_result, LTSDK_OK);
        assert_eq!(shutdown_result, LTSDK_OK);
        assert_eq!(plugin_ids, vec!["ltsdk2.linkdata", "ltsdk2.rdb"]);
    }
    #[test]
    fn ltsdk_oppw4_initialize_loads_game_root_mods() {
        let _guard = crate::game::test_context_lock();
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
            "import { character, log } from \"oppw4\";\nlog.info({ message: character.find({ id: \"zoro\" }).character.id });\n",
        )
        .expect("write entry");
        let game_root = CString::new(game_root.to_string_lossy().as_bytes()).expect("cstring");
        let plugin_root = CString::new(plugin_root.to_string_lossy().as_bytes()).expect("cstring");
        let init = LoaderSdkInit {
            game_root_utf8: game_root.as_ptr(),
            plugin_root_utf8: plugin_root.as_ptr(),
            ..LoaderSdkInit::default()
        };

        let init_result = unsafe { ltsdk_oppw4_initialize(&init) };
        assert!(wait_until_initialized(Duration::from_secs(5)));
        let shutdown_result = ltsdk_core_shutdown();

        assert_eq!(init_result, LTSDK_OK);
        assert_eq!(shutdown_result, LTSDK_OK);
    }

    #[test]
    fn ltsdk_oppw4_initialize_creates_disabled_nightly_config() {
        let _guard = crate::game::test_context_lock();
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let plugin_root = temp.path().join("plugins").join("sdk");
        fs::create_dir_all(game_root.join("mods")).expect("mods root");
        fs::create_dir_all(&plugin_root).expect("plugin root");
        let game_root_c = CString::new(game_root.to_string_lossy().as_bytes()).expect("cstring");
        let plugin_root_c =
            CString::new(plugin_root.to_string_lossy().as_bytes()).expect("cstring");
        let init = LoaderSdkInit {
            game_root_utf8: game_root_c.as_ptr(),
            plugin_root_utf8: plugin_root_c.as_ptr(),
            ..LoaderSdkInit::default()
        };

        let init_result = unsafe { ltsdk_oppw4_initialize(&init) };
        assert!(wait_until_initialized(Duration::from_secs(5)));
        let shutdown_result = ltsdk_core_shutdown();
        let config = fs::read_to_string(plugin_root.join("config.toml")).expect("read config");

        assert_eq!(init_result, LTSDK_OK);
        assert_eq!(shutdown_result, LTSDK_OK);
        for feature in crate::nightly::known_nightly_features() {
            assert!(config.contains(&format!("{feature}_enable = false")));
        }
    }
}
