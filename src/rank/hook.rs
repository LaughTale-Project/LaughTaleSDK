use super::RankCounterError;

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
const COUNT_RANK_MASK: &[u8] = &[1; 32];
#[cfg(windows)]
const COUNT_RANK_OVERWRITE_LEN: usize = 14;

#[cfg(windows)]
static ORIGINAL_COUNT_RANK: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static INSTALLATION: OnceLock<Mutex<Option<CountRankHook>>> = OnceLock::new();

#[cfg(windows)]
struct CountRankHook {
    _arena: CaveArena,
    _hook: InlineHook,
}

pub(super) fn ensure_available() -> Result<(), RankCounterError> {
    #[cfg(windows)]
    {
        return install_windows_hook();
    }
    #[cfg(not(windows))]
    Ok(())
}

#[cfg(windows)]
fn install_windows_hook() -> Result<(), RankCounterError> {
    let installation = INSTALLATION.get_or_init(|| Mutex::new(None));
    let mut guard = installation
        .lock()
        .map_err(|_| RankCounterError::StateUnavailable)?;
    if guard.is_some() {
        return Ok(());
    }

    let site = memory::scan(COUNT_RANK_PATTERN, COUNT_RANK_MASK)
        .ok_or(RankCounterError::HookSignatureNotFound)?;
    let installed = unsafe { build_hook(site) }
        .map_err(|details| RankCounterError::HookInstallationFailed { details })?;
    ORIGINAL_COUNT_RANK.store(installed._hook.trampoline, Ordering::Release);
    diagnostics::info(
        "rank",
        format!("rank counter count hook installed site=0x{site:x}"),
    );
    *guard = Some(installed);
    Ok(())
}

#[cfg(windows)]
unsafe fn build_hook(site: usize) -> Result<CountRankHook, String> {
    let mut arena = CaveArena::new(site)?;
    let hook = unsafe {
        InlineHook::install(
            &mut arena,
            site,
            count_rank_detour as *const () as usize,
            COUNT_RANK_OVERWRITE_LEN,
        )?
    };
    Ok(CountRankHook {
        _arena: arena,
        _hook: hook,
    })
}

#[cfg(windows)]
type CountRankFn = unsafe extern "system" fn(usize, u32, f32) -> u8;

#[cfg(windows)]
unsafe extern "system" fn count_rank_detour(row: usize, value: u32, divisor: f32) -> u8 {
    let original = ORIGINAL_COUNT_RANK.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    let original: CountRankFn = unsafe { mem::transmute(original) };
    let vanilla_grade = unsafe { original(row, value, divisor) };
    super::state::grade_for_hook().unwrap_or(vanilla_grade)
}
