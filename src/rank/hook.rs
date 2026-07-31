use super::RankCounterError;

#[cfg(windows)]
use super::RankCounterKind;

#[cfg(windows)]
use std::mem;
#[cfg(windows)]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use crate::diagnostics;
#[cfg(windows)]
use crate::fx::{
    arena::{CaveArena, InlineHook},
    memory,
};

#[cfg(windows)]
const COUNT_RANK_PATTERN: &[u8] = &[
    0x4c, 0x8d, 0x49, 0x64, 0x48, 0x8d, 0x41, 0x6a, 0x4d, 0x8b, 0xc1, 0x4c, 0x3b, 0xc8, 0x74, 0x10,
    0x66, 0x41, 0x83, 0x38, 0x01, 0x74, 0x09, 0x49, 0x83, 0xc0, 0x02, 0x4c, 0x3b, 0xc0, 0x75, 0xf0,
];
#[cfg(windows)]
const TIME_RANK_PATTERN: &[u8] = &[
    0x4c, 0x8d, 0x41, 0x64, 0x0f, 0x28, 0xd1, 0x48, 0x8d, 0x51, 0x6a, 0x49, 0x8b, 0xc0, 0x4c, 0x3b,
    0xc2, 0x74, 0x0f, 0x66, 0x83, 0x38, 0x00, 0x74, 0x09, 0x48, 0x83, 0xc0, 0x02, 0x48, 0x3b, 0xc2,
];
#[cfg(windows)]
const RANK_MASK: &[u8] = &[1; 32];
#[cfg(windows)]
const OVERWRITE_LEN: usize = 14;

#[cfg(windows)]
static ORIGINAL_COUNT_RANK: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static ORIGINAL_TIME_RANK: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static INSTALLATION: OnceLock<Mutex<Option<RankHooks>>> = OnceLock::new();

#[cfg(windows)]
struct InstalledHook {
    _arena: CaveArena,
    _hook: InlineHook,
}

#[cfg(windows)]
struct RankHooks {
    _count: InstalledHook,
    _time: InstalledHook,
}

pub(super) fn ensure_available() -> Result<(), RankCounterError> {
    #[cfg(windows)]
    {
        if crate::game::context().module_base.is_none() {
            return Ok(());
        }
        install_windows_hooks()
    }
    #[cfg(not(windows))]
    Ok(())
}

#[cfg(windows)]
fn install_windows_hooks() -> Result<(), RankCounterError> {
    let installation = INSTALLATION.get_or_init(|| Mutex::new(None));
    let mut guard = installation
        .lock()
        .map_err(|_| RankCounterError::StateUnavailable)?;
    if guard.is_some() {
        return Ok(());
    }

    let count_site =
        memory::scan_verified("count rank", COUNT_RANK_PATTERN, RANK_MASK).map_err(|_| {
            RankCounterError::HookSignatureNotFound {
                kind: RankCounterKind::Count,
            }
        })?;
    let time_site =
        memory::scan_verified("time rank", TIME_RANK_PATTERN, RANK_MASK).map_err(|_| {
            RankCounterError::HookSignatureNotFound {
                kind: RankCounterKind::Time,
            }
        })?;

    let count = unsafe { build_hook(count_site, count_rank_detour as *const () as usize) }
        .map_err(|details| RankCounterError::HookInstallationFailed {
            kind: RankCounterKind::Count,
            details,
        })?;
    ORIGINAL_COUNT_RANK.store(count._hook.trampoline, Ordering::Release);

    let time = unsafe { build_hook(time_site, time_rank_detour as *const () as usize) }.map_err(
        |details| RankCounterError::HookInstallationFailed {
            kind: RankCounterKind::Time,
            details,
        },
    )?;
    ORIGINAL_TIME_RANK.store(time._hook.trampoline, Ordering::Release);

    diagnostics::info(
        "rank",
        format!(
            "vanilla rank hooks installed count_site=0x{count_site:x} time_site=0x{time_site:x}"
        ),
    );
    *guard = Some(RankHooks {
        _count: count,
        _time: time,
    });
    Ok(())
}

#[cfg(windows)]
unsafe fn build_hook(site: usize, detour: usize) -> Result<InstalledHook, String> {
    let mut arena = CaveArena::new(site)?;
    let hook = unsafe { InlineHook::install(&mut arena, site, detour, OVERWRITE_LEN)? };
    Ok(InstalledHook {
        _arena: arena,
        _hook: hook,
    })
}

#[cfg(windows)]
type CountRankFn = unsafe extern "system" fn(usize, u32, f32) -> u8;
#[cfg(windows)]
type TimeRankFn = unsafe extern "system" fn(usize, f32) -> u8;

#[cfg(windows)]
unsafe extern "system" fn count_rank_detour(row: usize, value: u32, divisor: f32) -> u8 {
    let original = ORIGINAL_COUNT_RANK.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let original: CountRankFn = unsafe { mem::transmute(original) };
    let vanilla_grade = unsafe { original(row, value, divisor) };
    super::state::grade_count_for_hook(value, divisor).unwrap_or(vanilla_grade)
}

#[cfg(windows)]
unsafe extern "system" fn time_rank_detour(row: usize, value: f32) -> u8 {
    let original = ORIGINAL_TIME_RANK.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let original: TimeRankFn = unsafe { mem::transmute(original) };
    let vanilla_grade = unsafe { original(row, value) };
    super::state::grade_time_for_hook(value).unwrap_or(vanilla_grade)
}
