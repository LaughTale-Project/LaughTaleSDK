//! Process-wide game host context shared by LTSDK contracts.

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::diagnostics;

#[derive(Clone, Debug, Default)]
pub struct GameContext {
    pub game_root: Option<PathBuf>,
    pub mods_root: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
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
    if raw.is_absolute() && raw.is_file() {
        return Ok(raw.to_path_buf());
    }

    let context = context();
    let Some(mods_root) = context.mods_root else {
        return Err("mods root is not initialized".to_string());
    };

    let direct = mods_root.join(payload);
    if direct.is_file() {
        return Ok(direct);
    }

    let mut stack = vec![mods_root];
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
                diagnostics::write_log(format!("resolved payload {payload} to {}", path.display()));
                return Ok(path);
            }
        }
    }

    Err(format!("payload not found under mods root: {payload}"))
}
