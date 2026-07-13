use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::mission::MissionSnapshot;

use super::{
    RankCounterError, RankCounterHandle, RankCounterKind, RankCounterPhase, RankCounterSnapshot,
    RankRequirements,
};

const MAX_COUNTER_NAME_LEN: usize = 64;

static STORE: OnceLock<Mutex<RankCounterStore>> = OnceLock::new();
static COUNT_POLICY: AtomicRankPolicy = AtomicRankPolicy::new();
static TIME_POLICY: AtomicRankPolicy = AtomicRankPolicy::new();

struct AtomicRankPolicy {
    enabled: AtomicBool,
    thresholds: [AtomicU64; 5],
}

impl AtomicRankPolicy {
    const fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            thresholds: [
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
            ],
        }
    }

    fn publish(&self, requirements: &RankRequirements) {
        for (target, value) in self.thresholds.iter().zip(requirements.values()) {
            target.store(value.to_bits(), Ordering::Relaxed);
        }
        self.enabled.store(true, Ordering::Release);
    }

    fn clear(&self) {
        self.enabled.store(false, Ordering::Release);
    }

    #[cfg(any(windows, test))]
    fn grade(&self, kind: RankCounterKind, value: f64) -> Option<u8> {
        if !self.enabled.load(Ordering::Acquire) {
            return None;
        }
        let values = self
            .thresholds
            .each_ref()
            .map(|threshold| f64::from_bits(threshold.load(Ordering::Relaxed)));
        let requirements = RankRequirements {
            c: values[0],
            b: values[1],
            a: values[2],
            s: values[3],
            s_plus: values[4],
        };
        Some(requirements.grade(kind, value).slot())
    }
}

struct RankCounter {
    handle: RankCounterHandle,
    phase: RankCounterPhase,
    mission_sequence: Option<u64>,
    requirements: Option<RankRequirements>,
    in_use: bool,
}

impl RankCounter {
    fn snapshot(&self) -> RankCounterSnapshot {
        RankCounterSnapshot {
            counter: self.handle.clone(),
            phase: self.phase,
            mission_sequence: self.mission_sequence,
            requirements: self.requirements.clone(),
            in_use: self.in_use,
        }
    }
}

#[derive(Default)]
struct RankCounterStore {
    next_id: u64,
    mission: Option<MissionSnapshot>,
    active_count_counter: Option<u64>,
    active_time_counter: Option<u64>,
    counters: HashMap<u64, RankCounter>,
}

pub(super) fn create_counter(
    name: String,
    kind: RankCounterKind,
    source: super::RankCounterSource,
) -> Result<RankCounterHandle, RankCounterError> {
    validate_name(&name)?;
    let mut store = lock_store()?;
    store.next_id = store
        .next_id
        .checked_add(1)
        .ok_or(RankCounterError::CounterIdExhausted)?;
    let handle = RankCounterHandle {
        counter_id: store.next_id,
        name,
        kind,
        source,
    };
    let mission_sequence = store.mission.as_ref().map(|mission| mission.sequence);
    store.counters.insert(
        handle.counter_id,
        RankCounter {
            handle: handle.clone(),
            phase: if mission_sequence.is_some() {
                RankCounterPhase::Active
            } else {
                RankCounterPhase::Idle
            },
            mission_sequence,
            requirements: None,
            in_use: false,
        },
    );
    Ok(handle)
}

pub(super) fn use_requirements(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    requirements.validate(handle.kind)?;
    let mut store = lock_store()?;
    let mission_sequence = active_mission_sequence(&store)?;
    find_counter(&store, handle)?;
    reject_conflict(&store, handle)?;

    match handle.kind {
        RankCounterKind::Count => store.active_count_counter = Some(handle.counter_id),
        RankCounterKind::Time => store.active_time_counter = Some(handle.counter_id),
    }

    let counter = find_counter_mut(&mut store, handle)?;
    require_active_session(counter, mission_sequence)?;
    counter.requirements = Some(requirements.clone());
    counter.in_use = true;
    policy(handle.kind).publish(&requirements);
    Ok(counter.snapshot())
}

pub(super) fn counter_snapshot(
    handle: &RankCounterHandle,
) -> Result<RankCounterSnapshot, RankCounterError> {
    let store = lock_store()?;
    Ok(find_counter(&store, handle)?.snapshot())
}

pub(super) fn begin_mission(mission: MissionSnapshot) {
    let Ok(mut store) = lock_store() else {
        return;
    };
    store.active_count_counter = None;
    store.active_time_counter = None;
    for counter in store.counters.values_mut() {
        counter.phase = RankCounterPhase::Active;
        counter.mission_sequence = Some(mission.sequence);
        counter.requirements = None;
        counter.in_use = false;
    }
    store.mission = Some(mission);
    clear_policies();
}

pub(super) fn end_mission(sequence: u64) {
    let Ok(mut store) = lock_store() else {
        return;
    };
    if store.mission.as_ref().map(|mission| mission.sequence) != Some(sequence) {
        return;
    }
    for counter in store.counters.values_mut() {
        if counter.mission_sequence == Some(sequence) {
            counter.phase = RankCounterPhase::Frozen;
        }
    }
    store.mission = None;
    clear_policies();
}

#[cfg(any(windows, test))]
pub(super) fn grade_count_for_hook(value: u32, divisor: f32) -> Option<u8> {
    let normalized = if divisor.is_finite() && divisor > 0.0 {
        f64::from(value) / f64::from(divisor)
    } else {
        f64::from(value)
    };
    COUNT_POLICY.grade(RankCounterKind::Count, normalized)
}

#[cfg(any(windows, test))]
pub(super) fn grade_time_for_hook(value: f32) -> Option<u8> {
    value
        .is_finite()
        .then(|| TIME_POLICY.grade(RankCounterKind::Time, f64::from(value)))
        .flatten()
}

fn policy(kind: RankCounterKind) -> &'static AtomicRankPolicy {
    match kind {
        RankCounterKind::Count => &COUNT_POLICY,
        RankCounterKind::Time => &TIME_POLICY,
    }
}

fn clear_policies() {
    COUNT_POLICY.clear();
    TIME_POLICY.clear();
}

fn active_mission_sequence(store: &RankCounterStore) -> Result<u64, RankCounterError> {
    store
        .mission
        .as_ref()
        .map(|mission| mission.sequence)
        .ok_or(RankCounterError::NoActiveMission)
}

fn reject_conflict(
    store: &RankCounterStore,
    handle: &RankCounterHandle,
) -> Result<(), RankCounterError> {
    let active = match handle.kind {
        RankCounterKind::Count => store.active_count_counter,
        RankCounterKind::Time => store.active_time_counter,
    };
    let Some(active) = active else {
        return Ok(());
    };
    if active == handle.counter_id {
        return Ok(());
    }
    let name = store
        .counters
        .get(&active)
        .map(|counter| counter.handle.name.clone())
        .unwrap_or_else(|| "unknown".to_string());
    Err(RankCounterError::CriterionAlreadyControlled {
        kind: handle.kind,
        name,
    })
}

fn find_counter<'a>(
    store: &'a RankCounterStore,
    handle: &RankCounterHandle,
) -> Result<&'a RankCounter, RankCounterError> {
    store
        .counters
        .get(&handle.counter_id)
        .filter(|counter| counter.handle == *handle)
        .ok_or_else(|| RankCounterError::UnknownCounter {
            name: handle.name.clone(),
        })
}

fn find_counter_mut<'a>(
    store: &'a mut RankCounterStore,
    handle: &RankCounterHandle,
) -> Result<&'a mut RankCounter, RankCounterError> {
    store
        .counters
        .get_mut(&handle.counter_id)
        .filter(|counter| counter.handle == *handle)
        .ok_or_else(|| RankCounterError::UnknownCounter {
            name: handle.name.clone(),
        })
}

fn require_active_session(
    counter: &RankCounter,
    mission_sequence: u64,
) -> Result<(), RankCounterError> {
    match counter.phase {
        RankCounterPhase::Active if counter.mission_sequence == Some(mission_sequence) => Ok(()),
        RankCounterPhase::Frozen => Err(RankCounterError::CounterFrozen),
        _ => Err(RankCounterError::CounterNotActive),
    }
}

fn validate_name(name: &str) -> Result<(), RankCounterError> {
    if name.is_empty() {
        return Err(RankCounterError::InvalidCounterName { reason: "empty" });
    }
    if name.len() > MAX_COUNTER_NAME_LEN {
        return Err(RankCounterError::InvalidCounterName {
            reason: "longer than 64 bytes",
        });
    }
    if !name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        return Err(RankCounterError::InvalidCounterName {
            reason: "unsupported characters",
        });
    }
    Ok(())
}

fn lock_store() -> Result<std::sync::MutexGuard<'static, RankCounterStore>, RankCounterError> {
    store()
        .lock()
        .map_err(|_| RankCounterError::StateUnavailable)
}

fn store() -> &'static Mutex<RankCounterStore> {
    STORE.get_or_init(|| Mutex::new(RankCounterStore::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{DifficultyId, MissionMode};
    use crate::rank::RankCounterSource;

    fn mission(sequence: u64) -> MissionSnapshot {
        MissionSnapshot {
            sequence,
            id: "mission_0035".to_string(),
            runtime_id: 35,
            mode: MissionMode::FreeLog,
            difficulty: DifficultyId::Hard,
        }
    }

    #[test]
    fn vanilla_count_and_time_use_opposite_requirement_directions() {
        let count = RankRequirements {
            c: 100.0,
            b: 200.0,
            a: 300.0,
            s: 400.0,
            s_plus: 500.0,
        };
        let time = RankRequirements {
            c: 900.0,
            b: 720.0,
            a: 600.0,
            s: 480.0,
            s_plus: 360.0,
        };

        assert_eq!(
            count.grade(RankCounterKind::Count, 450.0),
            super::super::RankGrade::S
        );
        assert_eq!(
            time.grade(RankCounterKind::Time, 450.0),
            super::super::RankGrade::S
        );
        assert!(count.validate(RankCounterKind::Count).is_ok());
        assert!(time.validate(RankCounterKind::Time).is_ok());
    }

    #[test]
    fn mission_can_publish_one_vanilla_policy_per_rank_kind() {
        if let Ok(mut store) = lock_store() {
            *store = RankCounterStore::default();
        }
        clear_policies();
        let count = create_counter(
            "kills".to_string(),
            RankCounterKind::Count,
            RankCounterSource::Vanilla,
        )
        .expect("create count");
        let time = create_counter(
            "clear_time".to_string(),
            RankCounterKind::Time,
            RankCounterSource::Vanilla,
        )
        .expect("create time");
        begin_mission(mission(1));

        use_requirements(
            &count,
            RankRequirements {
                c: 100.0,
                b: 200.0,
                a: 300.0,
                s: 400.0,
                s_plus: 500.0,
            },
        )
        .expect("use count");
        use_requirements(
            &time,
            RankRequirements {
                c: 900.0,
                b: 720.0,
                a: 600.0,
                s: 480.0,
                s_plus: 360.0,
            },
        )
        .expect("use time");

        assert_eq!(grade_count_for_hook(450, 1.0), Some(4));
        assert_eq!(grade_time_for_hook(450.0), Some(4));
    }
}
