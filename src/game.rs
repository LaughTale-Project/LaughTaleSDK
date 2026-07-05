//! Process-wide game host context shared by LTSDK contracts.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::diagnostics;
use crate::ffi::{
    HostActiveCharacterFn, HostGameStatusFn, HostModuleBaseFn, HostReadMemoryFn, HostScanMemoryFn,
    HostWriteMemoryFn, Oppw4ActiveCharacter,
};
use crate::rdb::ReplacementSource;

#[derive(Clone, Debug, Default)]
pub struct GameContext {
    pub game_root: Option<PathBuf>,
    pub mods_root: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
    pub payload_roots: Vec<PathBuf>,
    pub payload_archives: Vec<PathBuf>,
    pub host_context: usize,
    pub module_base: Option<HostModuleBaseFn>,
    pub read_memory: Option<HostReadMemoryFn>,
    pub write_memory: Option<HostWriteMemoryFn>,
    pub scan_memory: Option<HostScanMemoryFn>,
    pub game_status: Option<HostGameStatusFn>,
    pub active_character: Option<HostActiveCharacterFn>,
}

static CONTEXT: OnceLock<RwLock<GameContext>> = OnceLock::new();

pub fn set_context(context: GameContext) {
    let cell = CONTEXT.get_or_init(|| RwLock::new(GameContext::default()));
    if let Ok(mut guard) = cell.write() {
        *guard = context;
    }
}

pub fn context() -> GameContext {
    CONTEXT
        .get_or_init(|| RwLock::new(GameContext::default()))
        .read()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

pub fn resolve_mod_payload(payload: &str) -> Result<PathBuf, String> {
    let raw = Path::new(payload);
    if raw.as_os_str().is_empty() {
        return Err("payload is empty".to_string());
    }
    if raw.is_absolute() {
        return Err("payload must be relative to mods/".to_string());
    }
    if raw.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir
                | std::path::Component::Prefix(_)
                | std::path::Component::RootDir
        )
    }) {
        return Err("payload must not escape mods/".to_string());
    }

    let context = context();
    let Some(mods_root) = context.mods_root else {
        return Err("mods root is not initialized".to_string());
    };

    let mut roots = context.payload_roots;
    roots.push(mods_root);
    roots.sort();
    roots.dedup();

    let mut direct_matches = roots
        .iter()
        .map(|root| root.join(payload))
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    direct_matches.sort();
    direct_matches.dedup();
    if let Some(path) = single_payload_match(payload, direct_matches)? {
        return Ok(path);
    }

    if raw.components().count() > 1 {
        return Err(format!(
            "payload not found under discovered payload roots: {payload}"
        ));
    }

    let mut matches = Vec::new();
    let mut stack = roots;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(payload))
            {
                matches.push(path);
            }
        }
    }
    matches.sort();
    matches.dedup();

    if let Some(path) = single_payload_match(payload, matches)? {
        diagnostics::write_log(format!("resolved payload {payload} to {}", path.display()));
        return Ok(path);
    }

    Err(format!(
        "payload not found under discovered payload roots: {payload}"
    ))
}

pub fn resolve_mod_payload_source(payload: &str) -> Result<ReplacementSource, String> {
    match resolve_mod_payload(payload) {
        Ok(path) => return Ok(ReplacementSource::file(path)),
        Err(reason) if !reason.starts_with("payload not found") => return Err(reason),
        Err(_) => {}
    }

    let raw = Path::new(payload);
    if raw.as_os_str().is_empty() {
        return Err("payload is empty".to_string());
    }
    if raw.is_absolute() {
        return Err("payload must be relative to mods/".to_string());
    }
    if raw.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir
                | std::path::Component::Prefix(_)
                | std::path::Component::RootDir
        )
    }) {
        return Err("payload must not escape mods/".to_string());
    }

    let context = context();
    let mut matches = Vec::new();
    for archive_path in context.payload_archives {
        if let Some(source) = resolve_zip_payload_source(&archive_path, payload)? {
            matches.push(source);
        }
    }

    match matches.len() {
        0 => Err(format!(
            "payload not found under discovered payload roots: {payload}"
        )),
        1 => Ok(matches.remove(0)),
        _ => Err(format!(
            "payload is ambiguous under discovered payload roots: {payload}"
        )),
    }
}

fn resolve_zip_payload_source(
    archive_path: &Path,
    payload: &str,
) -> Result<Option<ReplacementSource>, String> {
    let file = std::fs::File::open(archive_path).map_err(|error| {
        format!(
            "failed to open payload archive {}: {error}",
            archive_path.display()
        )
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        format!(
            "failed to read payload archive {}: {error}",
            archive_path.display()
        )
    })?;
    let payload_name = payload.replace('\\', "/");
    let mut found = None;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| {
            format!(
                "failed to read zip entry from {}: {error}",
                archive_path.display()
            )
        })?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry.name().replace('\\', "/");
        let matches = if payload_name.contains('/') {
            entry_name.eq_ignore_ascii_case(&payload_name)
        } else {
            Path::new(&entry_name)
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(&payload_name))
        };
        if !matches {
            continue;
        }
        if found.is_some() {
            return Err(format!(
                "payload is ambiguous under discovered payload roots: {payload}"
            ));
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| {
            format!(
                "failed to read payload {payload} from {}: {error}",
                archive_path.display()
            )
        })?;
        found = Some(ReplacementSource::memory(
            format!("{}!{}", archive_path.display(), entry_name),
            bytes,
        ));
    }

    Ok(found)
}

fn single_payload_match(payload: &str, matches: Vec<PathBuf>) -> Result<Option<PathBuf>, String> {
    match matches.as_slice() {
        [] => Ok(None),
        [path] => Ok(Some(path.clone())),
        _ => Err(format!(
            "payload is ambiguous under discovered payload roots: {payload}"
        )),
    }
}
#[must_use]
pub fn active_character() -> Option<Oppw4ActiveCharacter> {
    let context = context();
    if let Some(active_character) = context.active_character {
        let mut output = Oppw4ActiveCharacter::default();
        let code = unsafe { active_character(context.host_context as *mut _, &mut output) };
        if code == 0 && output.runtime_id != u16::MAX {
            return Some(output);
        }
    }
    crate::active_character::snapshot()
}
