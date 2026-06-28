//! Minimal file diagnostics for early in-game boot.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

pub fn init_log(path: impl Into<PathBuf>) {
    let cell = LOG_PATH.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(path.into());
    }
    write_log("diagnostics initialized");
}

pub fn write_log(message: impl AsRef<str>) {
    let Some(path) = current_log_path() else {
        return;
    };
    append_line(&path, message.as_ref());
}

fn current_log_path() -> Option<PathBuf> {
    let cell = LOG_PATH.get_or_init(|| Mutex::new(None));
    cell.lock().ok().and_then(|guard| guard.clone())
}

fn append_line(path: &Path, message: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = writeln!(file, "[{}] {message}", timestamp_ms());
}

fn timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}
