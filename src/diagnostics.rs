//! Minimal internal diagnostics for early in-game boot.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

struct LoggerState {
    path: Option<PathBuf>,
    started_at_ms: u128,
    started_at: Instant,
}

impl Default for LoggerState {
    fn default() -> Self {
        Self {
            path: None,
            started_at_ms: timestamp_ms(),
            started_at: Instant::now(),
        }
    }
}

pub fn init_log(path: impl Into<PathBuf>) {
    let cell = LOGGER.get_or_init(|| Mutex::new(LoggerState::default()));
    if let Ok(mut guard) = cell.lock() {
        guard.path = Some(path.into());
        guard.started_at_ms = timestamp_ms();
        guard.started_at = Instant::now();
    }
    info("diagnostics", "initialized");
}

pub fn info(target: &str, message: impl AsRef<str>) {
    log(Level::Info, target, message);
}

pub fn warn(target: &str, message: impl AsRef<str>) {
    log(Level::Warn, target, message);
}

pub fn error(target: &str, message: impl AsRef<str>) {
    log(Level::Error, target, message);
}

pub fn write_log(message: impl AsRef<str>) {
    info("ltsdk", message);
}

pub fn log(level: Level, target: &str, message: impl AsRef<str>) {
    let Some((path, started_at_ms, elapsed_ms)) = current_log_context() else {
        return;
    };
    append_line(
        &path,
        level,
        target,
        started_at_ms,
        elapsed_ms,
        message.as_ref(),
    );
}

fn current_log_context() -> Option<(PathBuf, u128, u128)> {
    let cell = LOGGER.get_or_init(|| Mutex::new(LoggerState::default()));
    cell.lock().ok().and_then(|guard| {
        guard.path.clone().map(|path| {
            (
                path,
                guard.started_at_ms,
                guard.started_at.elapsed().as_millis(),
            )
        })
    })
}

fn append_line(
    path: &Path,
    level: Level,
    target: &str,
    started_at_ms: u128,
    elapsed_ms: u128,
    message: &str,
) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = writeln!(
        file,
        "[{started_at_ms} +{elapsed_ms:06}ms {} {target}] {message}",
        level.label()
    );
}

fn timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}
