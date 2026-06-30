//! Process-wide game host context shared by LTSDK contracts.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::diagnostics;
use crate::ffi::{HostActiveCharacterFn, HostGameStatusFn, Oppw4ActiveCharacter};

#[derive(Clone, Debug, Default)]
pub struct GameContext {
    pub game_root: Option<PathBuf>,
    pub mods_root: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
    pub payload_roots: Vec<PathBuf>,
    pub host_context: usize,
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
    let active_character = context.active_character?;
    let mut output = Oppw4ActiveCharacter::default();
    let code = unsafe { active_character(context.host_context as *mut _, &mut output) };
    if code == 0 {
        Some(output)
    } else {
        diagnostics::write_log(format!("active_character provider failed code={code}"));
        None
    }
}
