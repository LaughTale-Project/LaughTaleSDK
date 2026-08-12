//! Tiny runtime wrapper that wires LTSDK contracts into `RustTS`.

mod sdk;

use crate::contracts::{
    DifficultyChanged, DifficultyChangedPayload, GameTick, MissionEnd, MissionEndPayload,
    MissionStart, MissionStartPayload, OverlayActionEvent, PlayerCharacterChanged,
    PlayerCharacterChangedPayload, RankResult, RankResultPayload, RewardsGranted,
    RewardsGrantedPayload, register_ltsdk_contracts_with_features,
};
use crate::diagnostics;
use crate::discovery::{DiscoveredMod, DiscoveryOutput, ModDiscovery};
use crate::game;
use crate::manifest::{ModLoadError, ModManifest};
use crate::nightly::NightlyFeatures;
use rustts::{
    RustTs, ScriptRetentionPolicy, ScriptSnapshot, VmError, VmOptions, VmProcessMemoryStats,
    VmQuickJsMemoryStats, VmStats,
};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LtsdkRuntimeOptions {
    pub cache_dir: PathBuf,
    pub worker_threads: usize,
    pub max_scripts_per_worker: usize,
    pub discovery_cache_dir: PathBuf,
    pub nightly_features: NightlyFeatures,
}

impl LtsdkRuntimeOptions {
    #[must_use]
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            worker_threads: 1,
            max_scripts_per_worker: 512,
            discovery_cache_dir: PathBuf::new(),
            nightly_features: NightlyFeatures::all_enabled(),
        }
    }

    #[must_use]
    pub fn with_nightly_features(mut self, nightly_features: NightlyFeatures) -> Self {
        self.nightly_features = nightly_features;
        self
    }

    #[must_use]
    pub fn with_discovery_capacity(mut self, discovered: &DiscoveryOutput) -> Self {
        self.max_scripts_per_worker =
            required_max_scripts_per_worker(self.worker_threads, discovered.script_count());
        self
    }
}

pub struct LtsdkRuntime {
    vm: RustTs,
    discovery_cache_dir: PathBuf,
    nightly_features: NightlyFeatures,
}

impl LtsdkRuntime {
    pub fn new(options: LtsdkRuntimeOptions) -> Result<Self, VmError> {
        let cache_dir = options.cache_dir;
        let discovery_cache_dir = if options.discovery_cache_dir.as_os_str().is_empty() {
            cache_dir.join("discovery")
        } else {
            options.discovery_cache_dir
        };
        let vm = RustTs::new(VmOptions {
            cache_dir: cache_dir.clone(),
            worker_threads: options.worker_threads,
            max_scripts_per_worker: options.max_scripts_per_worker,
            ..VmOptions::default()
        })?;
        register_ltsdk_contracts_with_features(vm.registry(), &options.nightly_features)?;
        Ok(Self {
            vm,
            discovery_cache_dir,
            nightly_features: options.nightly_features,
        })
    }

    #[must_use]
    pub fn vm(&self) -> &RustTs {
        &self.vm
    }

    pub fn load_mod_dir(&self, mod_dir: impl AsRef<Path>) -> Result<ScriptSnapshot, ModLoadError> {
        let mod_dir = mod_dir.as_ref();
        let manifest = ModManifest::read_from_dir(mod_dir)?;
        let entry_path = manifest.entry_path(mod_dir);
        let id = manifest.id;
        let previous_context = game::context();
        let mut loading_context = previous_context.clone();
        loading_context.payload_roots.push(mod_dir.to_path_buf());
        loading_context.payload_roots.sort();
        loading_context.payload_roots.dedup();
        loading_context.payload_archives.sort();
        loading_context.payload_archives.dedup();
        game::set_context(loading_context);

        match self
            .load_script_project_with_prelude(id.clone(), &entry_path)
            .map_err(|source| ModLoadError::LoadScript { id, source })
        {
            Ok(snapshot) => Ok(snapshot),
            Err(error) => {
                game::set_context(previous_context);
                Err(error)
            }
        }
    }

    pub fn load_mods_from_root(
        &self,
        root: impl AsRef<Path>,
    ) -> Result<Vec<ScriptSnapshot>, ModLoadError> {
        let discovered = ModDiscovery::new(root.as_ref(), self.discovery_cache_dir.clone())
            .discover()
            .map_err(|error| ModLoadError::Discovery(Box::new(error)))?;
        diagnostics::info(
            "runtime",
            format!(
                "discovery done scripts={} project_mods={} generated_scripts={} payload_roots={} payload_archives={}",
                discovered.script_count(),
                discovered.project_count(),
                discovered.generated_script_count(),
                discovered.payload_roots.len(),
                discovered.payload_archives.len()
            ),
        );
        self.load_discovered_mods(discovered)
    }

    pub fn load_discovered_mods(
        &self,
        discovered: DiscoveryOutput,
    ) -> Result<Vec<ScriptSnapshot>, ModLoadError> {
        let _rdb_batch = crate::rdb::begin_update_batch();
        let previous_context = game::context();
        let mut loading_context = previous_context.clone();
        loading_context
            .payload_roots
            .extend(discovered.payload_roots.clone());
        loading_context
            .payload_archives
            .extend(discovered.payload_archives.clone());
        loading_context.payload_roots.sort();
        loading_context.payload_roots.dedup();
        loading_context.payload_archives.sort();
        loading_context.payload_archives.dedup();
        game::set_context(loading_context);

        let mut snapshots = Vec::new();
        for discovered_mod in discovered.mods {
            let snapshot = match discovered_mod {
                DiscoveredMod::Project { id, entry, .. } => self
                    .load_script_project_with_prelude(id.clone(), &entry)
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
                DiscoveredMod::GeneratedScript { id, source, .. } => self
                    .vm
                    .load_script_with_policy(
                        id.clone(),
                        with_mod_prelude(&source, &id, &self.nightly_features),
                        ScriptRetentionPolicy::DemountWhenIdle,
                    )
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
            };
            match snapshot {
                Ok(snapshot) => {
                    if let Err(error) = self.unload_script_without_subscriptions(&snapshot.id) {
                        diagnostics::error(
                            "runtime",
                            format!(
                                "failed to demount idle script id={} error={error}",
                                snapshot.id
                            ),
                        );
                    }
                    snapshots.push(snapshot);
                }
                Err(error) => {
                    diagnostics::error(
                        "runtime",
                        format!("skipping mod after script load failure error={error}"),
                    );
                }
            }
        }
        self.log_stats_summary("runtime", "load_mods_from_root");
        Ok(snapshots)
    }

    pub fn stats(&self) -> Result<VmStats, VmError> {
        self.vm.stats()
    }

    pub fn log_stats_summary(&self, target: &str, label: &str) {
        let Ok(stats) = self.stats() else {
            diagnostics::warn(target, format!("stats collection failed label={label}"));
            return;
        };
        let process_memory = stats
            .process_memory
            .or_else(current_process_memory_fallback);
        let sync_memory_bytes = total_quickjs_bytes(&stats, |worker| worker.sync_quickjs_memory);
        let async_memory_bytes = total_quickjs_bytes(&stats, |worker| worker.async_quickjs_memory);
        let process_summary = process_memory
            .map(|memory| {
                format!(
                    " rss_mib={:.1} virt_mib={:.1}",
                    bytes_to_mib(memory.resident_bytes),
                    bytes_to_mib(memory.virtual_bytes)
                )
            })
            .unwrap_or_default();
        diagnostics::info(
            target,
            format!(
                "stats label={label} loaded_scripts={} active_scripts={} workers={} cache_entries={} quickjs_sync_mib={:.1} quickjs_async_mib={:.1}{process_summary}",
                stats.loaded_scripts,
                stats.memory.active_scripts,
                stats.worker_count,
                stats.cache_entries,
                bytes_to_mib(sync_memory_bytes),
                bytes_to_mib(async_memory_bytes),
            ),
        );
    }

    fn unload_script_without_subscriptions(&self, script_id: &str) -> Result<bool, VmError> {
        let snapshot = self.vm.runtime_snapshot()?;
        let Some(script) = snapshot
            .scripts
            .iter()
            .find(|script| script.script_id == script_id)
        else {
            return Ok(false);
        };
        if !script.subscriptions.is_empty() {
            return Ok(false);
        }
        self.vm.unload_script(script_id.to_string())?;
        diagnostics::info("runtime", format!("demounted idle script id={script_id}"));
        Ok(true)
    }
    pub fn write_sdk_files(&self, output_dir: impl AsRef<Path>) -> Result<(), VmError> {
        let output_dir = output_dir.as_ref();
        self.vm.registry().write_sdk_files(output_dir)?;
        sdk::enhance_generated_sdk(output_dir, &self.nightly_features)
    }

    pub fn emit_player_character_changed(
        &self,
        payload: &PlayerCharacterChangedPayload,
    ) -> Result<(), VmError> {
        self.vm
            .emit_callback::<PlayerCharacterChanged>(payload)
            .map(|_| ())
    }

    pub fn emit_game_tick(
        &self,
        payload: &crate::contracts::GameTickPayload,
    ) -> Result<(), VmError> {
        self.vm.emit_callback::<GameTick>(payload).map(|_| ())
    }

    pub fn emit_mission_start(&self, payload: &MissionStartPayload) -> Result<(), VmError> {
        self.vm.emit_callback::<MissionStart>(payload).map(|_| ())
    }

    pub fn emit_mission_end(&self, payload: &MissionEndPayload) -> Result<(), VmError> {
        self.vm.emit_callback::<MissionEnd>(payload).map(|_| ())
    }

    pub fn emit_difficulty_changed(
        &self,
        payload: &DifficultyChangedPayload,
    ) -> Result<(), VmError> {
        self.vm
            .emit_callback::<DifficultyChanged>(payload)
            .map(|_| ())
    }

    pub fn emit_rank_result(&self, payload: &RankResultPayload) -> Result<(), VmError> {
        self.vm.emit_callback::<RankResult>(payload).map(|_| ())
    }

    pub fn emit_rewards_granted(&self, payload: &RewardsGrantedPayload) -> Result<(), VmError> {
        self.vm.emit_callback::<RewardsGranted>(payload).map(|_| ())
    }

    pub fn emit_overlay_action(
        &self,
        payload: &crate::overlay::OverlayAction,
    ) -> Result<(), VmError> {
        self.vm
            .emit_callback::<OverlayActionEvent>(payload)
            .map(|_| ())
    }

    pub fn shutdown(self) -> Result<(), VmError> {
        self.vm.shutdown()
    }

    fn load_script_project_with_prelude(
        &self,
        id: String,
        entry_path: &Path,
    ) -> Result<ScriptSnapshot, VmError> {
        let wrapper_path = wrapper_entry_path(entry_path, &id)?;
        let source = fs::read_to_string(entry_path).map_err(VmError::from)?;
        fs::write(
            &wrapper_path,
            with_mod_prelude(&source, &id, &self.nightly_features),
        )
        .map_err(VmError::from)?;
        let result = self.vm.load_script_project(id, &wrapper_path);
        let _ = fs::remove_file(&wrapper_path);
        result
    }
}

fn with_mod_prelude(source: &str, mod_id: &str, nightly: &NightlyFeatures) -> String {
    let mut sections = Vec::new();
    if nightly.enabled("rank") {
        sections.push(sdk::RANK_PRELUDE.to_string());
    }
    if nightly.enabled("fx") {
        sections.push(sdk::FX_PRELUDE.to_string());
    }
    if nightly.enabled("overlay") {
        sections.push(sdk::overlay_prelude(mod_id));
    }
    sections.push(source.to_string());
    sections.join("\n")
}

fn wrapper_entry_path(entry_path: &Path, id: &str) -> Result<PathBuf, VmError> {
    let parent = entry_path.parent().ok_or_else(|| VmError::Resolve {
        details: format!("entry has no parent directory: {}", entry_path.display()),
    })?;
    let extension = entry_path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("ts");
    Ok(parent.join(format!(
        ".ltsdk-entry-{}.{}",
        sanitize_wrapper_id(id),
        extension
    )))
}

fn sanitize_wrapper_id(id: &str) -> String {
    id.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn required_max_scripts_per_worker(worker_threads: usize, script_count: usize) -> usize {
    let workers = worker_threads.max(1);
    script_count.div_ceil(workers).saturating_add(32).max(64)
}

fn total_quickjs_bytes(
    stats: &VmStats,
    selector: impl Fn(&rustts::VmWorkerStats) -> Option<VmQuickJsMemoryStats>,
) -> u64 {
    stats
        .workers
        .iter()
        .filter_map(selector)
        .map(|memory| memory.memory_used_bytes)
        .sum()
}

fn bytes_to_mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn current_process_memory_fallback() -> Option<VmProcessMemoryStats> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let resident_bytes = parse_linux_status_bytes(&status, "VmRSS:")?;
        let virtual_bytes = parse_linux_status_bytes(&status, "VmSize:")?;
        return Some(VmProcessMemoryStats {
            resident_bytes,
            virtual_bytes,
        });
    }
    #[cfg(windows)]
    {
        return current_process_memory_windows();
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(target_os = "linux")]
fn parse_linux_status_bytes(status: &str, prefix: &str) -> Option<u64> {
    let kib = status
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .and_then(|value| value.split_whitespace().next())
        .and_then(|value| value.parse::<u64>().ok())?;
    Some(kib * 1024)
}

#[cfg(windows)]
fn current_process_memory_windows() -> Option<VmProcessMemoryStats> {
    #[repr(C)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            counters: *mut ProcessMemoryCountersEx,
            size: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCountersEx {
        cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
        private_usage: 0,
    };
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok == 0 {
        return None;
    }
    Some(VmProcessMemoryStats {
        resident_bytes: counters.working_set_size as u64,
        virtual_bytes: counters.private_usage as u64,
    })
}
