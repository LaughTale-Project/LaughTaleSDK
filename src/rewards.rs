//! Reward observations captured at the game's result commit boundary.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::result::{MissionResultSnapshot, ResultGrade};

#[cfg(windows)]
const MAX_PENDING_REWARDS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RewardItem {
    pub item_id: i32,
    pub amount: i32,
    pub is_new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RewardsSnapshot {
    pub rank: ResultGrade,
    pub berry: Option<u64>,
    pub crew_points: Option<u32>,
    pub medals: Vec<RewardItem>,
    pub result: Option<MissionResultSnapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RawRewards {
    rank: u32,
    berry: u64,
}

static PENDING: OnceLock<Mutex<VecDeque<RawRewards>>> = OnceLock::new();
static LATEST_MEDALS: OnceLock<Mutex<Vec<RewardItem>>> = OnceLock::new();

pub(crate) fn drain_pending() -> Vec<RewardsSnapshot> {
    let Ok(mut pending) = pending().lock() else {
        return Vec::new();
    };
    pending
        .drain(..)
        .map(|raw| {
            let result = crate::result::latest().map(crate::result::snapshot);
            RewardsSnapshot {
                rank: ResultGrade::from_raw(raw.rank),
                berry: Some(raw.berry),
                crew_points: result.as_ref().and_then(|result| result.crew_points),
                medals: take_latest_medals(),
                result,
            }
        })
        .collect()
}

fn take_latest_medals() -> Vec<RewardItem> {
    LATEST_MEDALS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map(|mut medals| std::mem::take(&mut *medals))
        .unwrap_or_default()
}

#[cfg(windows)]
fn publish_medals(medals: Vec<RewardItem>) {
    if let Ok(mut latest) = LATEST_MEDALS
        .get_or_init(|| Mutex::new(Vec::new()))
        .try_lock()
    {
        *latest = medals;
    }
}

#[cfg(windows)]
fn publish(raw: RawRewards) {
    if let Ok(mut pending) = pending().try_lock() {
        if pending.len() == MAX_PENDING_REWARDS {
            pending.pop_front();
        }
        pending.push_back(raw);
    }
}

fn pending() -> &'static Mutex<VecDeque<RawRewards>> {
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

    use super::{RawRewards, RewardItem, publish, publish_medals};

    const PATTERN: &[u8] = &[
        0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18,
        0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xec, 0x30, 0x8b, 0xea,
    ];
    const MASK: &[u8] = &[1; 30];
    const OVERWRITE_LEN: usize = 15;
    const REWARD_SLOT_COUNT: usize = 8;
    const BERRY_TOTAL_SLOT: usize = 6;
    const ITEM_PATTERN: &[u8] = &[
        0x40, 0x55, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d, 0xac, 0x24, 0x80,
        0xed, 0xff, 0xff, 0xb8, 0x80, 0x13, 0x00, 0x00,
    ];
    const ITEM_MASK: &[u8] = &[1; 23];
    const ITEM_OVERWRITE_LEN: usize = 18;
    const ITEM_ENTRY_COUNT: usize = 40;
    const ITEM_ENTRY_WORDS: usize = 3;

    type RewardCommitFn = unsafe extern "system" fn(*mut u64, u32, u32, i32, i32, i32) -> *mut u64;
    type ItemRewardFn = unsafe extern "system" fn(*mut i32, u64, *const i32) -> u32;

    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static ITEM_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static INSTALLATION: OnceLock<Mutex<Option<InstalledHook>>> = OnceLock::new();
    static ITEM_INSTALLATION: OnceLock<Mutex<Option<InstalledHook>>> = OnceLock::new();

    struct InstalledHook {
        _arena: CaveArena,
        _hook: InlineHook,
    }

    pub(super) fn install() -> Result<(), String> {
        let installation = INSTALLATION.get_or_init(|| Mutex::new(None));
        let mut guard = installation
            .lock()
            .map_err(|_| "rewards hook state lock poisoned".to_string())?;
        if guard.is_some() {
            return Ok(());
        }
        let site = memory::scan(PATTERN, MASK)
            .ok_or_else(|| "reward commit signature not found".to_string())?;
        let mut arena = CaveArena::new(site)?;
        let hook = unsafe {
            InlineHook::install(
                &mut arena,
                site,
                reward_commit_detour as *const () as usize,
                OVERWRITE_LEN,
            )?
        };
        ORIGINAL.store(hook.trampoline, Ordering::Release);
        diagnostics::info("rewards", format!("reward hook installed site=0x{site:x}"));
        *guard = Some(InstalledHook {
            _arena: arena,
            _hook: hook,
        });
        Ok(())
    }

    pub(super) fn install_items() -> Result<(), String> {
        let installation = ITEM_INSTALLATION.get_or_init(|| Mutex::new(None));
        let mut guard = installation
            .lock()
            .map_err(|_| "reward item hook state lock poisoned".to_string())?;
        if guard.is_some() {
            return Ok(());
        }
        let site = memory::scan(ITEM_PATTERN, ITEM_MASK)
            .ok_or_else(|| "reward item signature not found".to_string())?;
        let mut arena = CaveArena::new(site)?;
        let hook = unsafe {
            InlineHook::install(
                &mut arena,
                site,
                item_reward_detour as *const () as usize,
                ITEM_OVERWRITE_LEN,
            )?
        };
        ITEM_ORIGINAL.store(hook.trampoline, Ordering::Release);
        diagnostics::info(
            "rewards",
            format!("reward item hook installed site=0x{site:x}"),
        );
        *guard = Some(InstalledHook {
            _arena: arena,
            _hook: hook,
        });
        Ok(())
    }

    unsafe extern "system" fn reward_commit_detour(
        reward_out: *mut u64,
        reward_param: u32,
        mission_or_reward: u32,
        rank_or_mode: i32,
        bonus_a: i32,
        bonus_b: i32,
    ) -> *mut u64 {
        let original = ORIGINAL.load(Ordering::Acquire);
        if original == 0 {
            return reward_out;
        }
        let original: RewardCommitFn = unsafe { mem::transmute(original) };
        let result = unsafe {
            original(
                reward_out,
                reward_param,
                mission_or_reward,
                rank_or_mode,
                bonus_a,
                bonus_b,
            )
        };
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Some(raw) = unsafe { read_rewards(reward_out, rank_or_mode) } {
                publish(raw);
            }
        }));
        result
    }

    unsafe fn read_rewards(reward_out: *const u64, rank: i32) -> Option<RawRewards> {
        if reward_out.is_null() {
            return None;
        }
        let slots = unsafe { std::slice::from_raw_parts(reward_out, REWARD_SLOT_COUNT) };
        Some(RawRewards {
            rank: rank.max(0) as u32,
            berry: slots[BERRY_TOTAL_SLOT],
        })
    }

    unsafe extern "system" fn item_reward_detour(
        out: *mut i32,
        reward_context: u64,
        previous: *const i32,
    ) -> u32 {
        let original = ITEM_ORIGINAL.load(Ordering::Acquire);
        if original == 0 {
            return 0;
        }
        let original: ItemRewardFn = unsafe { mem::transmute(original) };
        let result = unsafe { original(out, reward_context, previous) };
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Some(items) = unsafe { read_items(out) } {
                publish_medals(items);
            }
        }));
        result
    }

    unsafe fn read_items(out: *const i32) -> Option<Vec<RewardItem>> {
        if out.is_null() {
            return None;
        }
        let words = unsafe { std::slice::from_raw_parts(out, ITEM_ENTRY_COUNT * ITEM_ENTRY_WORDS) };
        Some(
            words
                .chunks_exact(ITEM_ENTRY_WORDS)
                .filter(|entry| entry[0] != 0)
                .map(|entry| RewardItem {
                    amount: entry[0],
                    item_id: entry[1],
                    is_new: entry[2] != 0,
                })
                .collect(),
        )
    }
}

pub(crate) fn install_hook() {
    #[cfg(windows)]
    if let Err(error) = hook::install() {
        crate::diagnostics::warn("rewards", format!("rewards hook unavailable: {error}"));
    }
    #[cfg(windows)]
    if let Err(error) = hook::install_items() {
        crate::diagnostics::warn("rewards", format!("reward item hook unavailable: {error}"));
    }
}
