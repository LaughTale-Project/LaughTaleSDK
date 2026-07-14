mod address;
mod bytes;
mod catalog;
mod handles;
mod hash;
mod parser;
mod scan;
mod source;
mod tracker;
mod virtual_file;
mod virtual_manager;

use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::linkdata::{HostRegisterFileProviderFn, Oppw4FileProvider};
use crate::{diagnostics, game};
use serde::{Deserialize, Serialize};

pub use address::{RdbAddressSuffix, RdbPayloadTail, parse_block_tail, parse_payload_tail};
pub use catalog::{NameHashEntry, parse_name_hash_catalog};
pub use handles::{VirtualHandle, VirtualHandleTable};
pub use hash::parse_prefixed_hex_hash;
pub use parser::{RdbBlock, RdbError, RdbHeader, RdbIndex, parse_rdb};
pub use scan::{
    ArchiveScan, ArchiveScanCounts, VirtualizedFile, scan_archive_names_with_catalog,
    scan_virtualized_names, scan_virtualized_names_with_catalog,
};
pub use source::{ModAsset, ReadSeek, ReplacementSource};
pub use virtual_file::{VirtualFile, open_virtual_replacement};
pub use virtual_manager::{
    VirtualManager, VirtualReplacement, assign_virtual_bin_offsets, attach_mod_file_sizes,
    build_virtualization_table_from_assets, build_virtualization_table_from_source,
};

const ARCHIVES: [&str; 8] = [
    "CharacterEditor",
    "FieldEditor4",
    "KIDSSystemResource",
    "MaterialEditor",
    "RRPreview",
    "ScreenLayout",
    "SequenceEditor",
    "system",
];
const FILETIME_TICKS_PER_SECOND: u64 = 10_000_000;
const WINDOWS_TO_UNIX_EPOCH_SECONDS: u64 = 11_644_473_600;

static BACKEND: OnceLock<Mutex<RdbBackend>> = OnceLock::new();
static CATALOG: OnceLock<BTreeMap<String, NameHashEntry>> = OnceLock::new();
static CATALOG_ENTRIES: OnceLock<Vec<NameHashEntry>> = OnceLock::new();
static PLUGIN_ID: OnceLock<CString> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdbReplaceReport {
    pub target_name: String,
    pub target_hash: u32,
    pub payload_size: u64,
    pub patch_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkinProfile {
    pub id: String,
    pub label: String,
    pub target_count: usize,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinActivationReport {
    pub profile_id: String,
    pub target_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RdbReplacementValidation {
    pub target_name: String,
    pub target_hash: u32,
    pub payload_source: ReplacementSource,
    pub payload_size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct VirtualReplacementTemplate {
    archive_name: String,
    file_name: String,
    hash: u32,
    rdb_block_offset: usize,
    original_data_offset: u32,
    original_bin_offset: Option<u32>,
    original_bin_size: Option<u32>,
    rdb_tail_offset: Option<usize>,
    original_tail: Option<String>,
    virtual_prefix: Option<Vec<u8>>,
}

impl VirtualReplacementTemplate {
    fn from_virtual_replacement(replacement: &VirtualReplacement) -> Self {
        Self {
            archive_name: replacement.archive_name.clone(),
            file_name: replacement.file_name.clone(),
            hash: replacement.hash,
            rdb_block_offset: replacement.rdb_block_offset,
            original_data_offset: replacement.original_data_offset,
            original_bin_offset: replacement.original_bin_offset,
            original_bin_size: replacement.original_bin_size,
            rdb_tail_offset: replacement.rdb_tail_offset,
            original_tail: replacement.original_tail.clone(),
            virtual_prefix: replacement.virtual_prefix.clone(),
        }
    }

    fn instantiate(&self, source: ReplacementSource, payload_size: u64) -> VirtualReplacement {
        VirtualReplacement {
            archive_name: self.archive_name.clone(),
            file_name: self.file_name.clone(),
            source,
            mod_size: Some(payload_size),
            hash: self.hash,
            rdb_block_offset: self.rdb_block_offset,
            original_data_offset: self.original_data_offset,
            original_bin_offset: self.original_bin_offset,
            original_bin_size: self.original_bin_size,
            virtual_bin_offset: None,
            rdb_tail_offset: self.rdb_tail_offset,
            original_tail: self.original_tail.clone(),
            virtual_prefix: self.virtual_prefix.clone(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct RdbReplacement {
    plugin_id: String,
    target_name: String,
    target_hash: u32,
    payload_source: ReplacementSource,
    payload_size: u64,
    virtual_replacement: Option<VirtualReplacement>,
}

#[derive(Default)]
struct RdbBackend {
    game_root: Option<PathBuf>,
    replacements: BTreeMap<String, RdbReplacement>,
    skin_profiles: BTreeMap<String, BTreeMap<String, RdbReplacement>>,
    manager: VirtualManager,
    manager_dirty: bool,
    update_batch_depth: usize,
    handle_sources: BTreeMap<u64, ReplacementSource>,
    virtual_replacement_cache: BTreeMap<String, Option<VirtualReplacementTemplate>>,
    archive_indexes: BTreeMap<String, RdbIndex>,
}

pub struct RdbUpdateBatch;

impl Drop for RdbUpdateBatch {
    fn drop(&mut self) {
        let backend = backend();
        if let Ok(mut guard) = backend.lock() {
            guard.finish_update_batch();
        }
    }
}

pub fn initialize(game_root: PathBuf) {
    let backend = backend();
    if let Ok(mut guard) = backend.lock() {
        guard.reset(game_root);
    }
    diagnostics::write_log("rdb backend initialized");
}

#[must_use]
pub fn begin_update_batch() -> RdbUpdateBatch {
    let backend = backend();
    if let Ok(mut guard) = backend.lock() {
        guard.update_batch_depth += 1;
    }
    RdbUpdateBatch
}

/// Registers the virtual RDB file provider with the host loader.
///
/// # Safety
///
/// `host_context` and `register` must be valid for the duration of this call and must
/// follow the loader ABI contract.
pub unsafe fn register_provider(
    host_context: *mut c_void,
    register: HostRegisterFileProviderFn,
) -> Result<(), String> {
    let plugin_id = PLUGIN_ID.get_or_init(|| CString::new("ltsdk2.rdb").expect("plugin id"));
    let provider = Oppw4FileProvider {
        plugin_id: plugin_id.as_ptr(),
        provider_context: std::ptr::null_mut(),
        open_path: Some(provider_open_path),
        read: Some(provider_read),
        close: Some(provider_close),
        size: Some(provider_size),
        file_time: Some(provider_file_time),
        seek: Some(provider_seek),
        patch_read: Some(provider_patch_read),
    };
    let code = unsafe { register(host_context, &provider) };
    if code == 0 {
        diagnostics::write_log("rdb file provider registered");
        Ok(())
    } else {
        Err(format!("register_file_provider failed code={code}"))
    }
}

#[allow(dead_code)]
pub fn replace_file(
    plugin_id: &str,
    target: &str,
    payload_path: &Path,
) -> Result<RdbReplaceReport, String> {
    replace_source(
        plugin_id,
        target,
        ReplacementSource::file(payload_path.to_path_buf()),
    )
}

pub fn replace_source(
    plugin_id: &str,
    target: &str,
    payload_source: ReplacementSource,
) -> Result<RdbReplaceReport, String> {
    let backend = backend();
    let mut guard = backend
        .lock()
        .map_err(|_| "rdb backend lock poisoned".to_string())?;
    guard.replace_source(plugin_id, target, payload_source)
}

#[allow(dead_code)]
pub(crate) fn validate_file_replacement(
    plugin_id: &str,
    target: &str,
    payload_path: &Path,
) -> Result<RdbReplacementValidation, String> {
    validate_source_replacement(
        plugin_id,
        target,
        ReplacementSource::file(payload_path.to_path_buf()),
    )
}

pub(crate) fn validate_source_replacement(
    plugin_id: &str,
    target: &str,
    payload_source: ReplacementSource,
) -> Result<RdbReplacementValidation, String> {
    let backend = backend();
    let guard = backend
        .lock()
        .map_err(|_| "rdb backend lock poisoned".to_string())?;
    guard.validate_source_replacement(plugin_id, target, payload_source)
}

pub fn is_known_target_name(target: &str) -> bool {
    normalize_target_name(target)
        .ok()
        .and_then(|target_name| find_catalog_entry(&target_name))
        .is_some()
}

pub fn find_target_name_by_hash(hash: u32) -> Option<String> {
    catalog_entries()
        .iter()
        .find(|entry| entry.hash == hash)
        .map(|entry| entry.name.clone())
}

pub fn replacement_count() -> usize {
    BACKEND
        .get()
        .and_then(|registry| registry.lock().ok().map(|guard| guard.replacements.len()))
        .unwrap_or(0)
}

pub fn skin_profiles() -> Vec<SkinProfile> {
    BACKEND
        .get()
        .and_then(|registry| registry.lock().ok().map(|guard| guard.skin_profiles()))
        .unwrap_or_default()
}

pub fn activate_skin_profile(profile_id: &str) -> Result<SkinActivationReport, String> {
    let backend = backend();
    let mut guard = backend
        .lock()
        .map_err(|_| "rdb backend lock poisoned".to_string())?;
    guard.activate_profile(profile_id)
}

impl RdbBackend {
    fn reset(&mut self, game_root: PathBuf) {
        self.game_root = Some(game_root);
        self.replacements.clear();
        self.skin_profiles.clear();
        self.manager = VirtualManager::default();
        self.manager_dirty = false;
        self.update_batch_depth = 0;
        self.handle_sources.clear();
        self.virtual_replacement_cache.clear();
        self.archive_indexes.clear();
    }

    #[allow(dead_code)]
    fn replace_file(
        &mut self,
        plugin_id: &str,
        target: &str,
        payload_path: &Path,
    ) -> Result<RdbReplaceReport, String> {
        self.replace_source(
            plugin_id,
            target,
            ReplacementSource::file(payload_path.to_path_buf()),
        )
    }

    fn replace_source(
        &mut self,
        plugin_id: &str,
        target: &str,
        payload_source: ReplacementSource,
    ) -> Result<RdbReplaceReport, String> {
        let validation = self.validate_source_replacement(plugin_id, target, payload_source)?;
        self.commit_validated_replacement(plugin_id, validation)
    }

    #[allow(dead_code)]
    fn validate_file_replacement(
        &self,
        plugin_id: &str,
        target: &str,
        payload_path: &Path,
    ) -> Result<RdbReplacementValidation, String> {
        self.validate_source_replacement(
            plugin_id,
            target,
            ReplacementSource::file(payload_path.to_path_buf()),
        )
    }

    fn validate_source_replacement(
        &self,
        _plugin_id: &str,
        target: &str,
        payload_source: ReplacementSource,
    ) -> Result<RdbReplacementValidation, String> {
        let target_name = normalize_target_name(target)?;
        let catalog_entry = find_catalog_entry(&target_name)
            .ok_or_else(|| format!("unknown RDB target: {target_name}"))?;
        let payload_size = payload_source.payload_size().map_err(|error| {
            format!("failed to read payload metadata {payload_source}: {error}")
        })?;
        if payload_size == 0 {
            return Err("payload is empty".to_string());
        }

        Ok(RdbReplacementValidation {
            target_name: catalog_entry.name,
            target_hash: catalog_entry.hash,
            payload_source,
            payload_size,
        })
    }

    fn commit_validated_replacement(
        &mut self,
        plugin_id: &str,
        validation: RdbReplacementValidation,
    ) -> Result<RdbReplaceReport, String> {
        let source = validation.payload_source.clone();
        let virtual_replacement = self.resolve_virtual_replacement(
            &validation.target_name,
            source.clone(),
            validation.payload_size,
        );
        if virtual_replacement.is_none() {
            diagnostics::write_log(format!(
                "rdb target registered without archive match target={} payload={}",
                validation.target_name, validation.payload_source
            ));
        }
        let is_virtual = virtual_replacement.is_some();

        let profile_id = skin_profile_id(plugin_id, &validation.payload_source);
        let key = validation.target_name.to_ascii_lowercase();
        let replacement = RdbReplacement {
            plugin_id: profile_id.clone(),
            target_name: validation.target_name.clone(),
            target_hash: validation.target_hash,
            payload_source: validation.payload_source.clone(),
            payload_size: validation.payload_size,
            virtual_replacement,
        };
        self.skin_profiles
            .entry(profile_id)
            .or_default()
            .insert(key.clone(), replacement.clone());
        self.replacements.insert(key, replacement);
        self.manager_dirty = true;
        if self.update_batch_depth == 0 {
            self.rebuild_manager();
        }

        diagnostics::write_log(format!(
            "rdb replace registered target={} hash=0x{:08x} payload={} bytes={} patches={} virtual={}",
            validation.target_name,
            validation.target_hash,
            validation.payload_source,
            validation.payload_size,
            self.replacements.len(),
            is_virtual
        ));
        Ok(RdbReplaceReport {
            target_name: validation.target_name,
            target_hash: validation.target_hash,
            payload_size: validation.payload_size,
            patch_count: self.replacements.len(),
        })
    }
    fn resolve_virtual_replacement(
        &mut self,
        target_name: &str,
        source: ReplacementSource,
        payload_size: u64,
    ) -> Option<VirtualReplacement> {
        let cache_key = target_name.to_ascii_lowercase();
        if !self.virtual_replacement_cache.contains_key(&cache_key) {
            self.populate_virtual_replacement_cache(target_name);
        }
        self.virtual_replacement_cache
            .get(&cache_key)
            .and_then(|cached| cached.as_ref())
            .map(|template| template.instantiate(source, payload_size))
    }

    fn populate_virtual_replacement_cache(&mut self, target_name: &str) {
        let Some(game_root) = self.game_root.as_ref() else {
            self.virtual_replacement_cache
                .insert(target_name.to_ascii_lowercase(), None);
            return;
        };
        let rdb_root = rdb_root(game_root);
        for archive in ARCHIVES {
            if !self.archive_indexes.contains_key(archive) {
                let rdb_path = rdb_root.join(format!("{archive}.rdb"));
                let Ok(bytes) = std::fs::read(&rdb_path) else {
                    continue;
                };
                let Ok(index) = parse_rdb(&bytes) else {
                    diagnostics::write_log(format!(
                        "{archive}: rdb parse failed path={}",
                        rdb_path.display()
                    ));
                    continue;
                };
                self.archive_indexes.insert(archive.to_string(), index);
            }
            let Some(index) = self.archive_indexes.get(archive) else {
                continue;
            };
            let scan =
                scan_archive_names_with_catalog(archive, index, [target_name], catalog_entries());
            if let Some(replacement) = build_virtualization_table_from_source(
                &scan,
                target_name,
                ReplacementSource::memory("rdb-template", Vec::new()),
                0,
            ) {
                self.virtual_replacement_cache.insert(
                    target_name.to_ascii_lowercase(),
                    Some(VirtualReplacementTemplate::from_virtual_replacement(
                        &replacement,
                    )),
                );
                return;
            }
        }
        self.virtual_replacement_cache
            .insert(target_name.to_ascii_lowercase(), None);
    }

    fn rebuild_manager(&mut self) {
        let replacements = self
            .replacements
            .values()
            .filter_map(|replacement| replacement.virtual_replacement.clone())
            .collect();
        let replacements = self.assign_virtual_offsets_like_legacy_patcher(replacements);
        self.manager.replace_replacements(replacements);
        self.manager_dirty = false;
    }

    fn skin_profiles(&self) -> Vec<SkinProfile> {
        self.skin_profiles
            .iter()
            .map(|(id, replacements)| SkinProfile {
                id: id.clone(),
                label: skin_profile_label(id),
                target_count: replacements.len(),
                active: !replacements.is_empty()
                    && replacements.iter().all(|(target, _)| {
                        self.replacements
                            .get(target)
                            .is_some_and(|active| active.plugin_id == *id)
                    }),
            })
            .collect()
    }

    fn activate_profile(&mut self, profile_id: &str) -> Result<SkinActivationReport, String> {
        let selected = self
            .skin_profiles
            .get(profile_id)
            .cloned()
            .ok_or_else(|| format!("unknown skin profile: {profile_id}"))?;
        let mut group_profiles = [profile_id.to_string()]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let mut group_targets = selected
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        loop {
            let mut changed = false;
            for (candidate_id, candidate) in &self.skin_profiles {
                if group_profiles.contains(candidate_id)
                    || !candidate
                        .keys()
                        .any(|target| group_targets.contains(target))
                {
                    continue;
                }
                group_profiles.insert(candidate_id.clone());
                group_targets.extend(candidate.keys().cloned());
                changed = true;
            }
            if !changed {
                break;
            }
        }
        self.replacements
            .retain(|_, replacement| !group_profiles.contains(&replacement.plugin_id));
        let target_count = selected.len();
        self.replacements.extend(selected);
        self.manager_dirty = true;
        if self.update_batch_depth == 0 {
            self.rebuild_manager();
        }
        diagnostics::info(
            "skins",
            format!("activated profile={profile_id} targets={target_count}"),
        );
        Ok(SkinActivationReport {
            profile_id: profile_id.to_string(),
            target_count,
        })
    }

    fn finish_update_batch(&mut self) {
        self.update_batch_depth = self.update_batch_depth.saturating_sub(1);
        if self.update_batch_depth == 0 && self.manager_dirty {
            self.rebuild_manager();
        }
    }

    fn assign_virtual_offsets_like_legacy_patcher(
        &self,
        mut replacements: Vec<VirtualReplacement>,
    ) -> Vec<VirtualReplacement> {
        let Some(game_root) = self.game_root.as_ref() else {
            return replacements;
        };
        let root = rdb_root(game_root);
        for archive in ARCHIVES {
            let bin_path = root.join(format!("{archive}.rdb.bin"));
            let Ok(metadata) = std::fs::metadata(&bin_path) else {
                continue;
            };
            replacements = assign_virtual_bin_offsets(replacements, archive, metadata.len());
        }
        replacements
    }

    unsafe fn open_path(&mut self, path: &str, out_handle: *mut u64) -> i32 {
        if out_handle.is_null() {
            return -1;
        }
        if self.manager.is_empty() {
            return 0;
        }
        let file_name = file_name_or_path(path);
        let opened = self
            .manager
            .open_by_path_fragment_with_replacement(&file_name)
            .ok()
            .flatten()
            .or_else(|| {
                self.manager
                    .open_by_path_fragment_with_replacement(path)
                    .ok()
                    .flatten()
            });
        let Some((handle, replacement)) = opened else {
            return 0;
        };
        self.handle_sources
            .insert(handle.as_raw(), replacement.source.clone());
        unsafe { *out_handle = handle.as_raw() };
        diagnostics::write_log(format!(
            "rdb virtual open file={} archive={} handle={}",
            replacement.file_name,
            replacement.archive_name,
            handle.as_raw()
        ));
        1
    }

    unsafe fn read(
        &mut self,
        handle: u64,
        buffer: *mut u8,
        bytes_to_read: u32,
        requested_offset: i64,
        out_bytes_read: *mut u32,
    ) -> i32 {
        if buffer.is_null() {
            return -1;
        }
        let handle = VirtualHandle::from_raw(handle);
        if requested_offset >= 0
            && self
                .manager
                .seek(handle, SeekFrom::Start(requested_offset as u64))
                .is_err()
        {
            return 0;
        }
        let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, bytes_to_read as usize) };
        let Ok(read) = self.manager.read(handle, buffer) else {
            return 0;
        };
        if !out_bytes_read.is_null() {
            unsafe { *out_bytes_read = read as u32 };
        }
        1
    }

    fn close(&mut self, handle: u64) -> i32 {
        let handle = VirtualHandle::from_raw(handle);
        if self.manager.close(handle) {
            self.handle_sources.remove(&handle.as_raw());
            1
        } else {
            0
        }
    }

    unsafe fn size(&mut self, handle: u64, out_size: *mut u64) -> i32 {
        if out_size.is_null() {
            return -1;
        }
        let Ok(size) = self.manager.size(VirtualHandle::from_raw(handle)) else {
            return 0;
        };
        unsafe { *out_size = size };
        1
    }

    unsafe fn file_time(&self, handle: u64, out_filetime: *mut u64) -> i32 {
        if out_filetime.is_null() {
            return -1;
        }
        let Some(filetime) = self
            .handle_sources
            .get(&handle)
            .and_then(ReplacementSource::modified_time)
            .and_then(system_time_to_filetime)
        else {
            return 0;
        };
        unsafe { *out_filetime = filetime };
        1
    }

    unsafe fn seek(
        &mut self,
        handle: u64,
        distance: i64,
        move_method: u32,
        out_position: *mut u64,
    ) -> i32 {
        let position = match move_method {
            0 => SeekFrom::Start(distance.max(0) as u64),
            1 => SeekFrom::Current(distance),
            2 => SeekFrom::End(distance),
            _ => return -1,
        };
        let Ok(position) = self.manager.seek(VirtualHandle::from_raw(handle), position) else {
            return 0;
        };
        if !out_position.is_null() {
            unsafe { *out_position = position };
        }
        1
    }

    unsafe fn patch_read(&self, path: &str, read_offset: u64, buffer: *mut u8, len: usize) -> i32 {
        if buffer.is_null() {
            return -1;
        }
        let Some(tracked) = tracker::tracked_read_from_path(path) else {
            return 0;
        };
        let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, len) };
        match tracked.kind {
            tracker::TrackedFileKind::Index => {
                let patched = self.manager.patch_archive_index_external_flags(
                    &tracked.archive_name,
                    read_offset,
                    buffer,
                );
                if patched > 0 {
                    diagnostics::write_log(format!(
                        "{} patch archive={} read=0x{read_offset:x}+0x{len:x} fields={patched}",
                        tracked.kind.label(),
                        tracked.archive_name
                    ));
                }
                patched as i32
            }
            tracker::TrackedFileKind::Data => {
                self.log_data_read_hits(&tracked.archive_name, read_offset, len);
                0
            }
        }
    }

    fn log_data_read_hits(&self, archive_name: &str, read_offset: u64, read_len: usize) {
        for replacement in self
            .manager
            .data_read_hits(archive_name, read_offset, read_len)
        {
            diagnostics::write_log(format!(
                "rdb bin hit archive={archive_name} read=0x{read_offset:x}+0x{read_len:x} file={} hash=0x{:08x} bin_offset=0x{:x} mod_size=0x{:x}",
                replacement.file_name,
                replacement.hash,
                replacement.original_bin_offset.unwrap_or_default(),
                replacement.mod_size.unwrap_or_default()
            ));
        }
    }
}

unsafe extern "system" fn provider_open_path(
    _context: *mut c_void,
    path_utf8: *const c_char,
    out_handle: *mut u64,
) -> i32 {
    if path_utf8.is_null() {
        return -1;
    }
    let path = unsafe { CStr::from_ptr(path_utf8) }.to_string_lossy();
    if crate::ffi::wait_for_oppw4_runtime_ready().is_err() {
        return 0;
    }
    with_backend(|backend| unsafe { backend.open_path(&path, out_handle) }).unwrap_or(0)
}

unsafe extern "system" fn provider_read(
    _context: *mut c_void,
    handle: u64,
    buffer: *mut u8,
    bytes_to_read: u32,
    requested_offset: i64,
    out_bytes_read: *mut u32,
) -> i32 {
    with_backend(|backend| unsafe {
        backend.read(
            handle,
            buffer,
            bytes_to_read,
            requested_offset,
            out_bytes_read,
        )
    })
    .unwrap_or(0)
}

unsafe extern "system" fn provider_close(_context: *mut c_void, handle: u64) -> i32 {
    with_backend(|backend| backend.close(handle)).unwrap_or(0)
}

unsafe extern "system" fn provider_size(
    _context: *mut c_void,
    handle: u64,
    out_size: *mut u64,
) -> i32 {
    with_backend(|backend| unsafe { backend.size(handle, out_size) }).unwrap_or(0)
}

unsafe extern "system" fn provider_file_time(
    _context: *mut c_void,
    handle: u64,
    out_filetime: *mut u64,
) -> i32 {
    with_backend(|backend| unsafe { backend.file_time(handle, out_filetime) }).unwrap_or(0)
}

unsafe extern "system" fn provider_seek(
    _context: *mut c_void,
    handle: u64,
    distance: i64,
    move_method: u32,
    out_position: *mut u64,
) -> i32 {
    with_backend(|backend| unsafe { backend.seek(handle, distance, move_method, out_position) })
        .unwrap_or(0)
}

unsafe extern "system" fn provider_patch_read(
    _context: *mut c_void,
    path_utf8: *const c_char,
    _os_handle: usize,
    read_offset: u64,
    buffer: *mut u8,
    len: usize,
) -> i32 {
    if path_utf8.is_null() {
        return -1;
    }
    let path = unsafe { CStr::from_ptr(path_utf8) }.to_string_lossy();
    if crate::ffi::wait_for_oppw4_runtime_ready().is_err() {
        return 0;
    }
    with_backend(|backend| unsafe { backend.patch_read(&path, read_offset, buffer, len) })
        .unwrap_or(0)
}

fn backend() -> &'static Mutex<RdbBackend> {
    BACKEND.get_or_init(|| Mutex::new(RdbBackend::default()))
}

fn with_backend<T>(action: impl FnOnce(&mut RdbBackend) -> T) -> Option<T> {
    let backend = BACKEND.get()?;
    let mut guard = backend.lock().ok()?;
    Some(action(&mut guard))
}

fn normalize_target_name(target: &str) -> Result<String, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("target is empty".to_string());
    }
    let path = Path::new(trimmed);
    if path.components().count() != 1 {
        return Err("target must be an RDB asset file name".to_string());
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| "target must be valid UTF-8".to_string())
}

fn skin_profile_id(plugin_id: &str, source: &ReplacementSource) -> String {
    if !matches!(plugin_id, "ltsdk2.rdb" | "ltsdk2.costume") {
        return plugin_id.to_string();
    }
    match source {
        ReplacementSource::File(path) => skin_profile_id_from_path(path, plugin_id),
        ReplacementSource::Memory { label, .. } => {
            let archive = label
                .split_once('!')
                .map_or(label.as_str(), |(archive, _)| archive);
            let archive = archive.strip_prefix("zip:").unwrap_or(archive);
            skin_profile_id_from_path(Path::new(archive), plugin_id)
        }
    }
}

fn skin_profile_id_from_path(source_path: &Path, fallback: &str) -> String {
    let components = source_path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    for root in ["mods", "discovery"] {
        if let Some(root_index) = components
            .iter()
            .position(|component| component.eq_ignore_ascii_case(root))
            && let Some(profile) = components.get(root_index + 1)
        {
            return Path::new(profile)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
    }
    source_path
        .file_stem()
        .filter(|stem| !stem.is_empty())
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback.to_string())
}

fn skin_profile_label(id: &str) -> String {
    id.replace(['_', '-'], " ")
}

fn find_catalog_entry(target: &str) -> Option<NameHashEntry> {
    catalog_by_lower_name()
        .get(&target.to_ascii_lowercase())
        .cloned()
}

fn catalog_by_lower_name() -> &'static BTreeMap<String, NameHashEntry> {
    CATALOG.get_or_init(|| {
        catalog_entries()
            .iter()
            .cloned()
            .map(|entry| (entry.name.to_ascii_lowercase(), entry))
            .collect()
    })
}

fn catalog_entries() -> &'static [NameHashEntry] {
    CATALOG_ENTRIES
        .get_or_init(|| match load_name_hash_catalog() {
            Ok(entries) => entries,
            Err(error) => {
                diagnostics::error(
                    "rdb",
                    format!("failed to load RDB name hash catalog: {error}"),
                );
                Vec::new()
            }
        })
        .as_slice()
}

fn load_name_hash_catalog() -> Result<Vec<NameHashEntry>, String> {
    let path = name_hash_catalog_candidates()
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "oppw4-data/name_hash_catalog.txt not found".to_string())?;
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    let entries = parse_name_hash_catalog(&bytes);
    if entries.is_empty() {
        return Err(format!("{} did not contain any RDB names", path.display()));
    }
    diagnostics::write_log(format!(
        "loaded RDB name hash catalog from {} entries={}",
        path.display(),
        entries.len()
    ));
    Ok(entries)
}

fn name_hash_catalog_candidates() -> Vec<PathBuf> {
    let context = game::context();
    let mut candidates = Vec::new();
    if let Some(plugin_root) = context.plugin_root {
        candidates.push(plugin_root.join("oppw4-data").join("name_hash_catalog.txt"));
    }
    if let Some(game_root) = context.game_root {
        candidates.push(
            game_root
                .join("plugins")
                .join("sdk")
                .join("oppw4-data")
                .join("name_hash_catalog.txt"),
        );
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("oppw4-data")
            .join("name_hash_catalog.txt"),
    );
    candidates
}

fn rdb_root(game_root: &Path) -> PathBuf {
    game_root
        .join("File")
        .join("CMN")
        .join("AssetRelease")
        .join("Retail")
}

fn file_name_or_path(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn system_time_to_filetime(time: SystemTime) -> Option<u64> {
    let duration = time.duration_since(UNIX_EPOCH).ok()?;
    let seconds = duration
        .as_secs()
        .checked_add(WINDOWS_TO_UNIX_EPOCH_SECONDS)?;
    seconds
        .checked_mul(FILETIME_TICKS_PER_SECOND)?
        .checked_add((duration.subsec_nanos() / 100) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn catalog_lookup_finds_known_character_texture() {
        let entry = find_catalog_entry("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t")
            .expect("known texture");

        assert_eq!(
            entry.name,
            "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"
        );
    }

    #[test]
    fn normalize_target_rejects_paths() {
        assert_eq!(
            normalize_target_name("CharacterEditor/foo.g1t").unwrap_err(),
            "target must be an RDB asset file name"
        );
    }

    #[test]
    fn backend_resolves_archive_and_patches_index_like_old_patcher() {
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let rdb_root = rdb_root(&game_root);
        std::fs::create_dir_all(&rdb_root).expect("rdb root");
        let target = "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t";
        let hash = find_catalog_entry(target).expect("catalog target").hash;
        std::fs::write(
            rdb_root.join("CharacterEditor.rdb"),
            fake_rdb_with_tail(hash, 0x1000, 0x2000),
        )
        .expect("rdb fixture");
        std::fs::write(rdb_root.join("CharacterEditor.rdb.bin"), vec![0; 0x10001])
            .expect("rdb bin fixture");
        let payload = temp.path().join("hair.g1t");
        std::fs::write(&payload, [1, 2, 3, 4, 5]).expect("payload");
        let mut backend = RdbBackend {
            game_root: Some(game_root),
            ..RdbBackend::default()
        };

        let report = backend
            .replace_file("test", target, &payload)
            .expect("register replacement");
        let mut buffer = vec![0xcc; 0x60];
        let patched = unsafe {
            backend.patch_read(
                r"D:\Game\CharacterEditor.rdb",
                0,
                buffer.as_mut_ptr(),
                buffer.len(),
            )
        };

        assert_eq!(report.patch_count, 1);
        assert_eq!(patched, 2);
        assert_eq!(&buffer[0x38..0x40], &5u64.to_le_bytes());
        assert_eq!(&buffer[0x4c..0x50], &0x10000u32.to_le_bytes());
        assert_eq!(
            backend
                .manager
                .data_read_hits("CharacterEditor", 0x1800, 0x20)[0]
                .virtual_bin_offset,
            Some(0x20000)
        );
    }

    #[test]
    fn backend_reset_drops_registered_replacements_and_handles() {
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let rdb_root = rdb_root(&game_root);
        std::fs::create_dir_all(&rdb_root).expect("rdb root");
        let target = "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t";
        let hash = find_catalog_entry(target).expect("catalog target").hash;
        std::fs::write(rdb_root.join("CharacterEditor.rdb"), fake_rdb(hash)).expect("rdb fixture");
        let payload = temp.path().join("hair.g1t");
        std::fs::write(&payload, [1, 2, 3, 4]).expect("payload");
        let mut backend = RdbBackend {
            game_root: Some(game_root.clone()),
            ..RdbBackend::default()
        };
        backend
            .replace_file("test", target, &payload)
            .expect("register replacement");
        let mut handle = 0;
        assert_eq!(unsafe { backend.open_path(target, &mut handle) }, 1);

        backend.reset(game_root);
        let mut next_handle = 0;

        assert!(backend.replacements.is_empty());
        assert_eq!(unsafe { backend.open_path(target, &mut next_handle) }, 0);
        assert_eq!(backend.close(handle), 0);
    }

    #[test]
    fn backend_provider_opens_and_reads_mod_payload() {
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let rdb_root = rdb_root(&game_root);
        std::fs::create_dir_all(&rdb_root).expect("rdb root");
        let target = "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t";
        let hash = find_catalog_entry(target).expect("catalog target").hash;
        std::fs::write(rdb_root.join("CharacterEditor.rdb"), fake_rdb(hash)).expect("rdb fixture");
        let payload = temp.path().join("hair.g1t");
        std::fs::write(&payload, [9, 8, 7, 6]).expect("payload");
        let mut backend = RdbBackend {
            game_root: Some(game_root),
            ..RdbBackend::default()
        };
        backend
            .replace_file("test", target, &payload)
            .expect("register replacement");

        let mut handle = 0;
        let opened = unsafe { backend.open_path(target, &mut handle) };
        let mut size = 0;
        let sized = unsafe { backend.size(handle, &mut size) };
        let mut buffer = [0u8; 4];
        let mut read = 0;
        let read_code = unsafe { backend.read(handle, buffer.as_mut_ptr(), 4, 0, &mut read) };
        let closed = backend.close(handle);

        assert_eq!(opened, 1);
        assert_ne!(handle, 0);
        assert_eq!(sized, 1);
        assert_eq!(size, 4);
        assert_eq!(read_code, 1);
        assert_eq!(read, 4);
        assert_eq!(buffer, [9, 8, 7, 6]);
        assert_eq!(closed, 1);
    }

    #[test]
    fn activating_skin_profile_preserves_open_handles_and_switches_new_reads() {
        let temp = tempdir().expect("temp dir");
        let game_root = temp.path().join("game");
        let rdb_root = rdb_root(&game_root);
        std::fs::create_dir_all(&rdb_root).expect("rdb root");
        let target = "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t";
        let hash = find_catalog_entry(target).expect("catalog target").hash;
        std::fs::write(rdb_root.join("CharacterEditor.rdb"), fake_rdb(hash)).expect("rdb fixture");
        let first = temp.path().join("first.g1t");
        let second = temp.path().join("second.g1t");
        std::fs::write(&first, [1, 1, 1, 1]).expect("first payload");
        std::fs::write(&second, [2, 2, 2, 2]).expect("second payload");
        let mut backend = RdbBackend {
            game_root: Some(game_root),
            ..RdbBackend::default()
        };

        backend
            .replace_file("whitebeard_prime", target, &first)
            .expect("first profile");
        backend
            .replace_file("whitebeard_legacy", target, &second)
            .expect("second profile");
        let mut old_handle = 0;
        assert_eq!(unsafe { backend.open_path(target, &mut old_handle) }, 1);

        let activated = backend
            .activate_profile("whitebeard_prime")
            .expect("activate first profile");
        let mut new_handle = 0;
        assert_eq!(unsafe { backend.open_path(target, &mut new_handle) }, 1);
        let mut old_bytes = [0; 4];
        let mut new_bytes = [0; 4];
        let mut old_read = 0;
        let mut new_read = 0;
        assert_eq!(
            unsafe { backend.read(old_handle, old_bytes.as_mut_ptr(), 4, 0, &mut old_read) },
            1
        );
        assert_eq!(
            unsafe { backend.read(new_handle, new_bytes.as_mut_ptr(), 4, 0, &mut new_read) },
            1
        );

        assert_eq!(activated.target_count, 1);
        assert_eq!(old_bytes, [2, 2, 2, 2]);
        assert_eq!(new_bytes, [1, 1, 1, 1]);
        assert_eq!(backend.skin_profiles().len(), 2);
        assert!(
            backend
                .skin_profiles()
                .iter()
                .any(|profile| profile.id == "whitebeard_prime" && profile.active)
        );
    }

    #[test]
    fn generic_rdb_replacements_are_grouped_by_mod_or_discovery_directory() {
        let zipped = ReplacementSource::memory(
            r"C:\game\mods\whitebeard_prime.zip!CharacterEditor\skin.g1t",
            vec![1],
        );
        let cached = ReplacementSource::file(
            r"C:\game\plugins\.ltsdk-cache\discovery\whitebeard_legacy\assets\skin.g1t".into(),
        );

        assert_eq!(skin_profile_id("ltsdk2.rdb", &zipped), "whitebeard_prime");
        assert_eq!(
            skin_profile_id("ltsdk2.costume", &cached),
            "whitebeard_legacy"
        );
    }
    fn fake_rdb(hash: u32) -> Vec<u8> {
        let mut bytes = vec![0; 0x50];
        bytes[0..8].copy_from_slice(b"_DRK0000");
        bytes[0x08..0x0c].copy_from_slice(&0x20u32.to_le_bytes());
        bytes[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x20..0x24].copy_from_slice(b"IDRK");
        bytes[0x28..0x2c].copy_from_slice(&0x30u32.to_le_bytes());
        bytes[0x44..0x48].copy_from_slice(&hash.to_le_bytes());
        bytes
    }
    fn fake_rdb_with_tail(hash: u32, bin_offset: u32, bin_size: u32) -> Vec<u8> {
        let tail = format!("{bin_offset:x}@{bin_size:x}\0");
        let tail_len = tail.len();
        let block_len = 0x30 + tail_len;
        let mut bytes = vec![0; 0x20 + block_len];
        bytes[0..8].copy_from_slice(b"_DRK0000");
        bytes[0x08..0x0c].copy_from_slice(&0x20u32.to_le_bytes());
        bytes[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
        let block = 0x20;
        bytes[block..block + 4].copy_from_slice(b"IDRK");
        bytes[block + 0x08..block + 0x0c].copy_from_slice(&(block_len as u32).to_le_bytes());
        bytes[block + 0x10..block + 0x14].copy_from_slice(&(tail_len as u32).to_le_bytes());
        bytes[block + 0x18..block + 0x1c].copy_from_slice(&bin_size.to_le_bytes());
        bytes[block + 0x24..block + 0x28].copy_from_slice(&hash.to_le_bytes());
        bytes[block + 0x30..block + 0x30 + tail_len].copy_from_slice(tail.as_bytes());
        bytes
    }
}
