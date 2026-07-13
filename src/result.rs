//! Result-screen observations captured by the game hook and drained by the runtime thread.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::mission::MissionSnapshot;
use crate::rank::RankGrade;

#[cfg(windows)]
const MAX_PENDING_RESULTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResultGrade {
    pub raw_slot: u8,
    pub grade: Option<RankGrade>,
}

impl ResultGrade {
    #[must_use]
    pub const fn from_raw(raw_slot: u32) -> Self {
        let raw_slot = if raw_slot > u8::MAX as u32 {
            u8::MAX
        } else {
            raw_slot as u8
        };
        let grade = match raw_slot {
            0 => Some(RankGrade::D),
            1 => Some(RankGrade::C),
            2 => Some(RankGrade::B),
            3 => Some(RankGrade::A),
            4 => Some(RankGrade::S),
            5 => Some(RankGrade::SPlus),
            _ => None,
        };
        Self { raw_slot, grade }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionResultSnapshot {
    pub mission: Option<MissionSnapshot>,
    pub mission_runtime_id: u32,
    pub state: u32,
    pub count: ResultGrade,
    pub time: ResultGrade,
    pub merge: ResultGrade,
    pub final_grade: ResultGrade,
    pub crew_points: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RawMissionResult {
    pub mission_runtime_id: u32,
    pub state: u32,
    pub count_rank: u32,
    pub time_rank: u32,
    pub merge_rank: u32,
    pub final_rank: u32,
    pub crew_points: u32,
}

static PENDING: OnceLock<Mutex<VecDeque<RawMissionResult>>> = OnceLock::new();
static LATEST: OnceLock<Mutex<Option<RawMissionResult>>> = OnceLock::new();

pub(crate) fn drain_pending() -> Vec<RawMissionResult> {
    let Ok(mut pending) = pending().lock() else {
        return Vec::new();
    };
    pending.drain(..).collect()
}

pub(crate) fn latest() -> Option<RawMissionResult> {
    LATEST
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|value| *value)
}

pub(crate) fn snapshot(raw: RawMissionResult) -> MissionResultSnapshot {
    let mission = crate::mission::current()
        .filter(|mission| u32::from(mission.runtime_id) == raw.mission_runtime_id);
    MissionResultSnapshot {
        mission,
        mission_runtime_id: raw.mission_runtime_id,
        state: raw.state,
        count: ResultGrade::from_raw(raw.count_rank),
        time: ResultGrade::from_raw(raw.time_rank),
        merge: ResultGrade::from_raw(raw.merge_rank),
        final_grade: ResultGrade::from_raw(raw.final_rank),
        crew_points: Some(raw.crew_points),
    }
}

#[cfg(windows)]
fn publish(raw: RawMissionResult) {
    if let Ok(mut latest) = LATEST.get_or_init(|| Mutex::new(None)).try_lock() {
        if latest.as_ref() == Some(&raw) {
            return;
        }
        *latest = Some(raw);
    } else {
        return;
    }
    if let Ok(mut pending) = pending().try_lock() {
        if pending.len() == MAX_PENDING_RESULTS {
            pending.pop_front();
        }
        pending.push_back(raw);
    }
}

fn pending() -> &'static Mutex<VecDeque<RawMissionResult>> {
    PENDING.get_or_init(|| Mutex::new(VecDeque::new()))
}

#[cfg(windows)]
mod hook {
    use std::mem;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};

    use crate::diagnostics;
    use crate::fx::{
        arena::{CaveArena, InlineHook},
        memory,
    };

    use super::{RawMissionResult, publish};

    const PATTERN: &[u8] = &[
        0x40, 0x55, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d, 0xac, 0x24, 0x20,
        0xe3, 0xff, 0xff, 0xb8, 0xe0, 0x1d, 0x00, 0x00,
    ];
    const MASK: &[u8] = &[1; 23];
    const OVERWRITE_LEN: usize = 18;
    const STATE_OFFSET: usize = 0x10;
    const COUNT_RANK_OFFSET: usize = 0x34;
    const TIME_RANK_OFFSET: usize = 0x38;
    const FINAL_RANK_OFFSET: usize = 0x3c;
    const MISSION_ID_OFFSET: usize = 0x40;
    const MERGE_RANK_OFFSET: usize = 0x2a4;
    const CREW_POINTS_OFFSET: usize = 0x498 + 12 * 4;

    type ResultStateFn = unsafe extern "system" fn(*mut u8);

    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static INSTALLATION: OnceLock<Mutex<Option<InstalledHook>>> = OnceLock::new();

    struct InstalledHook {
        _arena: CaveArena,
        _hook: InlineHook,
    }

    pub(super) fn install() -> Result<(), String> {
        let installation = INSTALLATION.get_or_init(|| Mutex::new(None));
        let mut guard = installation
            .lock()
            .map_err(|_| "result hook state lock poisoned".to_string())?;
        if guard.is_some() {
            return Ok(());
        }
        let site = memory::scan(PATTERN, MASK)
            .ok_or_else(|| "result state signature not found".to_string())?;
        let mut arena = CaveArena::new(site)?;
        let hook = unsafe {
            InlineHook::install(
                &mut arena,
                site,
                result_state_detour as *const () as usize,
                OVERWRITE_LEN,
            )?
        };
        ORIGINAL.store(hook.trampoline, Ordering::Release);
        diagnostics::info("result", format!("result hook installed site=0x{site:x}"));
        *guard = Some(InstalledHook {
            _arena: arena,
            _hook: hook,
        });
        Ok(())
    }

    unsafe extern "system" fn result_state_detour(result_state: *mut u8) {
        let original = ORIGINAL.load(Ordering::Acquire);
        if original == 0 {
            return;
        }
        let original: ResultStateFn = unsafe { mem::transmute(original) };
        unsafe { original(result_state) };
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Some(raw) = unsafe { read_result(result_state) } {
                publish(raw);
            }
        }));
    }

    unsafe fn read_result(base: *const u8) -> Option<RawMissionResult> {
        if base.is_null() {
            return None;
        }
        Some(RawMissionResult {
            mission_runtime_id: unsafe { read_u32(base, MISSION_ID_OFFSET) },
            state: unsafe { read_u32(base, STATE_OFFSET) },
            count_rank: unsafe { read_u32(base, COUNT_RANK_OFFSET) },
            time_rank: unsafe { read_u32(base, TIME_RANK_OFFSET) },
            merge_rank: unsafe { read_u32(base, MERGE_RANK_OFFSET) },
            final_rank: unsafe { read_u32(base, FINAL_RANK_OFFSET) },
            crew_points: unsafe { read_u32(base, CREW_POINTS_OFFSET) },
        })
    }

    unsafe fn read_u32(base: *const u8, offset: usize) -> u32 {
        unsafe { (base.add(offset) as *const u32).read_unaligned() }
    }
}

pub(crate) fn install_hook() {
    #[cfg(windows)]
    if let Err(error) = hook::install() {
        crate::diagnostics::warn("result", format!("result hook unavailable: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_result_grade_preserves_raw_slot() {
        assert_eq!(
            ResultGrade::from_raw(9),
            ResultGrade {
                raw_slot: 9,
                grade: None,
            }
        );
    }
}
