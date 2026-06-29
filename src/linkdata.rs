//! Minimal LinkData virtual file backend used by `moveset.replace`.

use std::collections::{BTreeMap, btree_map::Entry};
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use plugin_sdk::linkdata::{LinkDataArchive, LinkDataEntryId, LinkDataFile};

use crate::diagnostics;

pub type HostRegisterFileProviderFn =
    unsafe extern "system" fn(host_context: *mut c_void, provider: *const Oppw4FileProvider) -> i32;
pub type Oppw4ProviderOpenPathFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    path_utf8: *const c_char,
    out_handle: *mut u64,
) -> i32;
pub type Oppw4ProviderReadFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    handle: u64,
    buffer: *mut u8,
    bytes_to_read: u32,
    requested_offset: i64,
    out_bytes_read: *mut u32,
) -> i32;
pub type Oppw4ProviderCloseFn =
    unsafe extern "system" fn(provider_context: *mut c_void, handle: u64) -> i32;
pub type Oppw4ProviderSizeFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    handle: u64,
    out_size: *mut u64,
) -> i32;
pub type Oppw4ProviderFileTimeFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    handle: u64,
    out_filetime: *mut u64,
) -> i32;
pub type Oppw4ProviderSeekFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    handle: u64,
    distance: i64,
    move_method: u32,
    out_position: *mut u64,
) -> i32;
pub type Oppw4ProviderPatchReadFn = unsafe extern "system" fn(
    provider_context: *mut c_void,
    path_utf8: *const c_char,
    os_handle: usize,
    read_offset: u64,
    buffer: *mut u8,
    len: usize,
) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Oppw4FileProvider {
    pub plugin_id: *const c_char,
    pub provider_context: *mut c_void,
    pub open_path: Option<Oppw4ProviderOpenPathFn>,
    pub read: Option<Oppw4ProviderReadFn>,
    pub close: Option<Oppw4ProviderCloseFn>,
    pub size: Option<Oppw4ProviderSizeFn>,
    pub file_time: Option<Oppw4ProviderFileTimeFn>,
    pub seek: Option<Oppw4ProviderSeekFn>,
    pub patch_read: Option<Oppw4ProviderPatchReadFn>,
}

static BACKEND: OnceLock<Mutex<LinkDataBackend>> = OnceLock::new();
static PLUGIN_ID: OnceLock<CString> = OnceLock::new();

pub fn initialize(game_root: PathBuf) {
    let backend = BACKEND.get_or_init(|| Mutex::new(LinkDataBackend::default()));
    if let Ok(mut guard) = backend.lock() {
        guard.game_root = Some(game_root);
    }
    diagnostics::write_log("linkdata backend initialized");
}

pub fn register_provider(
    host_context: *mut c_void,
    register: HostRegisterFileProviderFn,
) -> Result<(), String> {
    let plugin_id = PLUGIN_ID.get_or_init(|| CString::new("ltsdk2.linkdata").expect("plugin id"));
    let provider = Oppw4FileProvider {
        plugin_id: plugin_id.as_ptr(),
        provider_context: std::ptr::null_mut(),
        open_path: Some(provider_open_path),
        read: Some(provider_read),
        close: Some(provider_close),
        size: Some(provider_size),
        file_time: None,
        seek: Some(provider_seek),
        patch_read: None,
    };
    let code = unsafe { register(host_context, &provider) };
    if code == 0 {
        diagnostics::write_log("linkdata file provider registered");
        Ok(())
    } else {
        Err(format!("register_file_provider failed code={code}"))
    }
}

pub fn replace_entry(
    plugin_id: &str,
    file: LinkDataFile,
    entry: u32,
    payload: Vec<u8>,
) -> Result<LinkDataReplaceReport, String> {
    let backend = BACKEND.get_or_init(|| Mutex::new(LinkDataBackend::default()));
    let mut guard = backend
        .lock()
        .map_err(|_| "linkdata backend lock poisoned".to_string())?;
    guard.replace_entry(plugin_id, file, LinkDataEntryId::new(entry), payload)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkDataReplaceReport {
    pub patch_count: usize,
}

#[derive(Default)]
struct LinkDataBackend {
    game_root: Option<PathBuf>,
    states: BTreeMap<LinkDataFileKey, LinkDataState>,
}

impl LinkDataBackend {
    fn replace_entry(
        &mut self,
        plugin_id: &str,
        file: LinkDataFile,
        entry: LinkDataEntryId,
        payload: Vec<u8>,
    ) -> Result<LinkDataReplaceReport, String> {
        let state = self.state_for_file_mut(file);
        state.replace_entry(plugin_id, entry, payload)?;
        let patch_count = state.patch_count();
        diagnostics::write_log(format!(
            "linkdata replace registered file={} entry={} patches={}",
            file.file_name(),
            entry.get(),
            patch_count
        ));
        Ok(LinkDataReplaceReport { patch_count })
    }

    unsafe fn open_path(&mut self, path: &str, out_handle: *mut u64) -> i32 {
        if out_handle.is_null() {
            return -1;
        }
        let Some(file) = linkdata_file_from_path(path) else {
            return 0;
        };
        let Some(game_root) = self.game_root.clone() else {
            diagnostics::write_log("linkdata open ignored: game root missing");
            return 0;
        };
        let state = self.state_for_file_mut(file);
        if !state.has_patches() {
            return 0;
        }
        let base_path = game_root.join(file.relative_path());
        match state.open(&base_path) {
            Ok(handle) => {
                unsafe { *out_handle = handle };
                diagnostics::write_log(format!(
                    "linkdata virtual open file={} handle={handle}",
                    file.file_name()
                ));
                1
            }
            Err(error) => {
                diagnostics::write_log(format!(
                    "linkdata virtual open failed file={} error={error}",
                    file.file_name()
                ));
                0
            }
        }
    }

    unsafe fn read(
        &mut self,
        handle: u64,
        buffer: *mut u8,
        bytes_to_read: u32,
        requested_offset: i64,
        out_bytes_read: *mut u32,
    ) -> i32 {
        self.states
            .values_mut()
            .find(|state| state.has_handle(handle))
            .map(|state| {
                state.read(
                    handle,
                    buffer,
                    bytes_to_read,
                    requested_offset,
                    out_bytes_read,
                )
            })
            .unwrap_or(0)
    }

    fn close(&mut self, handle: u64) -> i32 {
        self.states
            .values_mut()
            .find_map(|state| state.close(handle))
            .map(|_| 1)
            .unwrap_or(0)
    }

    unsafe fn size(&mut self, handle: u64, out_size: *mut u64) -> i32 {
        self.states
            .values_mut()
            .find(|state| state.has_handle(handle))
            .map(|state| state.size(handle, out_size))
            .unwrap_or(0)
    }

    unsafe fn seek(
        &mut self,
        handle: u64,
        distance: i64,
        move_method: u32,
        out_position: *mut u64,
    ) -> i32 {
        self.states
            .values_mut()
            .find(|state| state.has_handle(handle))
            .map(|state| state.seek(handle, distance, move_method, out_position))
            .unwrap_or(0)
    }

    fn state_for_file_mut(&mut self, file: LinkDataFile) -> &mut LinkDataState {
        match self.states.entry(LinkDataFileKey::from(file)) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(LinkDataState::default()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LinkDataFileKey {
    A,
}

impl From<LinkDataFile> for LinkDataFileKey {
    fn from(file: LinkDataFile) -> Self {
        match file {
            LinkDataFile::A => Self::A,
        }
    }
}

#[derive(Default)]
struct LinkDataState {
    edits: BTreeMap<LinkDataEntryId, EntryPatch>,
    file: Option<VirtualFile>,
}

impl LinkDataState {
    fn has_patches(&self) -> bool {
        !self.edits.is_empty()
    }

    fn patch_count(&self) -> usize {
        self.edits.len()
    }

    fn has_handle(&self, handle: u64) -> bool {
        self.file
            .as_ref()
            .is_some_and(|file| file.has_handle(handle))
    }

    fn replace_entry(
        &mut self,
        plugin_id: &str,
        entry: LinkDataEntryId,
        payload: Vec<u8>,
    ) -> Result<(), String> {
        if let Some(existing) = self.edits.get(&entry) {
            if existing.plugin_id != plugin_id {
                return Err(format!("entry already owned by {}", existing.plugin_id));
            }
        }
        self.edits.insert(
            entry,
            EntryPatch {
                plugin_id: plugin_id.to_string(),
                payload,
            },
        );
        self.file = None;
        Ok(())
    }

    fn open(&mut self, base_path: &Path) -> Result<u64, String> {
        self.ensure_file(base_path)?;
        self.file
            .as_mut()
            .map(VirtualFile::open)
            .ok_or_else(|| "virtual file missing".to_string())
    }

    fn read(
        &mut self,
        handle: u64,
        buffer: *mut u8,
        bytes_to_read: u32,
        requested_offset: i64,
        out_bytes_read: *mut u32,
    ) -> i32 {
        self.file
            .as_mut()
            .map(|file| unsafe {
                file.read(
                    handle,
                    buffer,
                    bytes_to_read,
                    requested_offset,
                    out_bytes_read,
                )
            })
            .unwrap_or(0)
    }

    fn close(&mut self, handle: u64) -> Option<()> {
        self.file.as_mut()?.close(handle)
    }

    fn size(&mut self, handle: u64, out_size: *mut u64) -> i32 {
        self.file
            .as_ref()
            .filter(|file| file.has_handle(handle))
            .map(|file| unsafe { file.size(out_size) })
            .unwrap_or(0)
    }

    fn seek(
        &mut self,
        handle: u64,
        distance: i64,
        move_method: u32,
        out_position: *mut u64,
    ) -> i32 {
        self.file
            .as_mut()
            .map(|file| unsafe { file.seek(handle, distance, move_method, out_position) })
            .unwrap_or(0)
    }

    fn ensure_file(&mut self, base_path: &Path) -> Result<(), String> {
        if self.file.is_some() {
            return Ok(());
        }
        let base = std::fs::read(base_path).map_err(|error| {
            format!(
                "base read failed path={} error={error}",
                base_path.display()
            )
        })?;
        let archive = LinkDataArchive::parse(base).map_err(|error| error.to_string())?;
        let edits = self
            .edits
            .iter()
            .map(|(entry, patch)| (*entry, patch.payload.clone()))
            .collect();
        let patched = archive
            .rebuild_with_entry_payloads(&edits)
            .map_err(|error| error.to_string())?;
        self.file = Some(VirtualFile::new(patched));
        Ok(())
    }
}

struct EntryPatch {
    plugin_id: String,
    payload: Vec<u8>,
}

struct VirtualFile {
    bytes: Vec<u8>,
    next_handle: u64,
    positions: BTreeMap<u64, usize>,
}

impl VirtualFile {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            next_handle: 1,
            positions: BTreeMap::new(),
        }
    }

    fn has_handle(&self, handle: u64) -> bool {
        self.positions.contains_key(&handle)
    }

    fn open(&mut self) -> u64 {
        let handle = self.next_handle;
        self.next_handle += 1;
        self.positions.insert(handle, 0);
        handle
    }

    fn close(&mut self, handle: u64) -> Option<()> {
        self.positions.remove(&handle).map(|_| ())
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
        let Some(position) = self.positions.get_mut(&handle) else {
            return 0;
        };
        if requested_offset >= 0 {
            *position = requested_offset as usize;
        }
        let start = (*position).min(self.bytes.len());
        let end = (start + bytes_to_read as usize).min(self.bytes.len());
        let read = end.saturating_sub(start);
        unsafe {
            std::ptr::copy_nonoverlapping(self.bytes[start..end].as_ptr(), buffer, read);
            if !out_bytes_read.is_null() {
                *out_bytes_read = read as u32;
            }
        }
        *position = end;
        1
    }

    unsafe fn size(&self, out_size: *mut u64) -> i32 {
        if out_size.is_null() {
            return -1;
        }
        unsafe { *out_size = self.bytes.len() as u64 };
        1
    }

    unsafe fn seek(
        &mut self,
        handle: u64,
        distance: i64,
        move_method: u32,
        out_position: *mut u64,
    ) -> i32 {
        let Some(position) = self.positions.get_mut(&handle) else {
            return 0;
        };
        let base = match move_method {
            0 => 0i64,
            1 => *position as i64,
            2 => self.bytes.len() as i64,
            _ => return 0,
        };
        let new_position = base.saturating_add(distance);
        if new_position < 0 {
            return 0;
        }
        *position = new_position as usize;
        if !out_position.is_null() {
            unsafe { *out_position = *position as u64 };
        }
        1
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

fn with_backend<T>(action: impl FnOnce(&mut LinkDataBackend) -> T) -> Option<T> {
    let backend = BACKEND.get()?;
    let mut guard = backend.lock().ok()?;
    Some(action(&mut guard))
}

fn linkdata_file_from_path(path: &str) -> Option<LinkDataFile> {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| name.eq_ignore_ascii_case(LinkDataFile::A.file_name()))
        .map(|_| LinkDataFile::A)
}
