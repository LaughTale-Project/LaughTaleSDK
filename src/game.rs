//! Process-wide game host context shared by LTSDK contracts.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

#[cfg(test)]
use std::sync::{Mutex, MutexGuard};

use crate::diagnostics;
use crate::ffi::{
    HostActiveCharacterFn, HostGameStatusFn, HostModuleBaseFn, HostReadMemoryFn, HostScanMemoryFn,
    HostWriteMemoryFn, Oppw4ActiveCharacter,
};
use crate::limits::{MAX_MOD_ZIP_ENTRIES, read_to_end_limited, validate_mod_payload_size};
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

#[cfg(test)]
static TEST_CONTEXT_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn test_context_lock() -> MutexGuard<'static, ()> {
    TEST_CONTEXT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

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
    if let Some(source) = resolve_exact_zip_payload_source(payload)? {
        return Ok(source);
    }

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

fn resolve_exact_zip_payload_source(payload: &str) -> Result<Option<ReplacementSource>, String> {
    let Some(spec) = payload.strip_prefix("zip:") else {
        return Ok(None);
    };
    let Some((archive, entry)) = spec.rsplit_once('!') else {
        return Err(format!(
            "zip payload must use zip:<archive>!<entry>: {payload}"
        ));
    };
    validate_relative_payload_path(archive, "zip payload archive")?;
    validate_relative_payload_path(entry, "zip payload entry")?;

    let context = context();
    let Some(mods_root) = context.mods_root else {
        return Err("mods root is not initialized".to_string());
    };
    let archive_path = mods_root.join(archive);
    if !context
        .payload_archives
        .iter()
        .any(|known| paths_equal_case_insensitive(known, &archive_path))
    {
        return Err(format!("payload archive was not discovered: {archive}"));
    }

    read_exact_zip_payload_source(&archive_path, entry, payload).map(Some)
}

fn validate_relative_payload_path(value: &str, label: &str) -> Result<(), String> {
    let raw = Path::new(value);
    if raw.as_os_str().is_empty() {
        return Err(format!("{label} is empty"));
    }
    if raw.is_absolute()
        || raw.components().any(|component| {
            matches!(
                component,
                std::path::Component::ParentDir
                    | std::path::Component::Prefix(_)
                    | std::path::Component::RootDir
            )
        })
    {
        return Err(format!("{label} must be relative and stay under mods/"));
    }
    Ok(())
}

fn paths_equal_case_insensitive(left: &Path, right: &Path) -> bool {
    left.to_string_lossy()
        .eq_ignore_ascii_case(&right.to_string_lossy())
}

fn read_exact_zip_payload_source(
    archive_path: &Path,
    entry_payload: &str,
    payload_label: &str,
) -> Result<ReplacementSource, String> {
    let mut matches = read_zip_payload_sources(archive_path, entry_payload, payload_label, true)?;
    match matches.len() {
        0 => Err(format!(
            "payload not found under discovered payload roots: {payload_label}"
        )),
        1 => Ok(matches.remove(0)),
        _ => Err(format!(
            "payload is ambiguous inside archive: {payload_label}"
        )),
    }
}

fn resolve_zip_payload_source(
    archive_path: &Path,
    payload: &str,
) -> Result<Option<ReplacementSource>, String> {
    let mut matches = read_zip_payload_sources(archive_path, payload, payload, false)?;
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches.remove(0))),
        _ => Err(format!(
            "payload is ambiguous under discovered payload roots: {payload}"
        )),
    }
}

fn read_zip_payload_sources(
    archive_path: &Path,
    payload: &str,
    payload_label: &str,
    exact_entry: bool,
) -> Result<Vec<ReplacementSource>, String> {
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
    if archive.len() > MAX_MOD_ZIP_ENTRIES {
        return Err(format!(
            "payload archive has too many entries: {} (max {MAX_MOD_ZIP_ENTRIES})",
            archive.len()
        ));
    }
    let payload_name = payload.replace('\\', "/");
    let mut found = Vec::new();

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
        let matches = if exact_entry || payload_name.contains('/') {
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
        validate_mod_payload_size(entry.size(), &entry_name)?;
        let entry_size = entry.size();
        let bytes = read_to_end_limited(&mut entry, entry_size, &entry_name).map_err(|error| {
            format!(
                "failed to read payload {payload_label} from {}: {error}",
                archive_path.display()
            )
        })?;
        found.push(ReplacementSource::memory(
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn exact_zip_payload_resolves_archive_entry_without_cross_archive_ambiguity() {
        let _guard = test_context_lock();
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        std::fs::create_dir_all(&mods).expect("mods dir");
        let first = mods.join("first.zip");
        let second = mods.join("second.zip");
        write_zip_entry(&first, "MaterialEditor/shared.g1t", b"first");
        write_zip_entry(&second, "MaterialEditor/shared.g1t", b"second");

        set_context(GameContext {
            mods_root: Some(mods.clone()),
            payload_archives: vec![first.clone(), second],
            ..GameContext::default()
        });

        let source = resolve_mod_payload_source("zip:first.zip!MaterialEditor/shared.g1t")
            .expect("exact payload");
        assert_eq!(source.payload_size().expect("payload size"), 5);
    }

    #[test]
    fn exact_zip_payload_allows_bang_in_archive_name() {
        let _guard = test_context_lock();
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        std::fs::create_dir_all(&mods).expect("mods dir");
        let archive = mods.join("Boku wa Dokuta, Toni Toni Choppa!.zip");
        write_zip_entry(&archive, "MaterialEditor/chopper.g1t", b"chopper");

        set_context(GameContext {
            mods_root: Some(mods),
            payload_archives: vec![archive],
            ..GameContext::default()
        });

        let source = resolve_mod_payload_source(
            "zip:Boku wa Dokuta, Toni Toni Choppa!.zip!MaterialEditor/chopper.g1t",
        )
        .expect("exact payload with bang");
        assert_eq!(source.payload_size().expect("payload size"), 7);
    }
    fn write_zip_entry(path: &Path, name: &str, bytes: &[u8]) {
        let file = std::fs::File::create(path).expect("zip file");
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        writer.write_all(bytes).expect("zip payload");
        writer.finish().expect("finish zip");
    }
}
