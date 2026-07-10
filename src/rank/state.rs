use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::mission::MissionSnapshot;

use super::{
    RankCounterError, RankCounterHandle, RankCounterPhase, RankCounterSnapshot, RankRequirements,
};

const NO_GRADE: u8 = u8::MAX;
const MAX_COUNTER_NAME_LEN: usize = 64;

static STORE: OnceLock<Mutex<RankCounterStore>> = OnceLock::new();
static ACTIVE_COUNT_GRADE: AtomicU8 = AtomicU8::new(NO_GRADE);

struct RankCounter {
    handle: RankCounterHandle,
    phase: RankCounterPhase,
    mission_sequence: Option<u64>,
    value: u64,
    requirements: Option<RankRequirements>,
    used_for_count: bool,
}

impl RankCounter {
    fn snapshot(&self) -> RankCounterSnapshot {
        RankCounterSnapshot {
            counter: self.handle.clone(),
            phase: self.phase,
            mission_sequence: self.mission_sequence,
            value: self.value,
            grade: self
                .requirements
                .as_ref()
                .map(|rules| rules.grade(self.value)),
            requirements: self.requirements.clone(),
            used_for_count: self.used_for_count,
        }
    }
}

#[derive(Default)]
struct RankCounterStore {
    next_id: u64,
    mission: Option<MissionSnapshot>,
    active_count_counter: Option<u64>,
    counters: HashMap<u64, RankCounter>,
}

pub(super) fn create_counter(name: String) -> Result<RankCounterHandle, RankCounterError> {
    validate_name(&name)?;
    let mut store = lock_store()?;
    store.next_id = store
        .next_id
        .checked_add(1)
        .ok_or(RankCounterError::CounterIdExhausted)?;
    let handle = RankCounterHandle {
        counter_id: store.next_id,
        name,
    };
    let mission_sequence = store.mission.as_ref().map(|mission| mission.sequence);
    let phase = if mission_sequence.is_some() {
        RankCounterPhase::Active
    } else {
        RankCounterPhase::Idle
    };
    store.counters.insert(
        handle.counter_id,
        RankCounter {
            handle: handle.clone(),
            phase,
            mission_sequence,
            value: 0,
            requirements: None,
            used_for_count: false,
        },
    );
    Ok(handle)
}

pub(super) fn add_points(
    handle: &RankCounterHandle,
    points: u64,
) -> Result<RankCounterSnapshot, RankCounterError> {
    mutate_active_counter(handle, |counter| {
        counter.value = counter
            .value
            .checked_add(points)
            .ok_or(RankCounterError::CounterValueOverflow)?;
        Ok(())
    })
}

pub(super) fn set_requirements(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    requirements.validate()?;
    mutate_active_counter(handle, move |counter| {
        counter.requirements = Some(requirements);
        Ok(())
    })
}

pub(super) fn use_for_count(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    let mut store = lock_store()?;
    let mission_sequence = active_mission_sequence(&store)?;
    find_counter(&store, handle)?;
    reject_conflicting_count_counter(&store, handle)?;

    store.active_count_counter = Some(handle.counter_id);
    let counter = find_counter_mut(&mut store, handle)?;
    require_active_session(counter, mission_sequence)?;
    counter.requirements = Some(requirements);
    counter.used_for_count = true;
    let snapshot = counter.snapshot();
    publish_active_grade(&snapshot);
    Ok(snapshot)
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
    for counter in store.counters.values_mut() {
        counter.phase = RankCounterPhase::Active;
        counter.mission_sequence = Some(mission.sequence);
        counter.value = 0;
        counter.requirements = None;
        counter.used_for_count = false;
    }
    store.mission = Some(mission);
    ACTIVE_COUNT_GRADE.store(NO_GRADE, Ordering::Release);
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
    ACTIVE_COUNT_GRADE.store(NO_GRADE, Ordering::Release);
}

#[cfg(any(windows, test))]
pub(super) fn grade_for_hook() -> Option<u8> {
    let grade = ACTIVE_COUNT_GRADE.load(Ordering::Acquire);
    (grade != NO_GRADE).then_some(grade)
}

fn mutate_active_counter(
    handle: &RankCounterHandle,
    mutate: impl FnOnce(&mut RankCounter) -> Result<(), RankCounterError>,
) -> Result<RankCounterSnapshot, RankCounterError> {
    let mut store = lock_store()?;
    let mission_sequence = active_mission_sequence(&store)?;
    let counter = find_counter_mut(&mut store, handle)?;
    require_active_session(counter, mission_sequence)?;
    mutate(counter)?;
    let snapshot = counter.snapshot();
    if snapshot.used_for_count {
        publish_active_grade(&snapshot);
    }
    Ok(snapshot)
}

fn active_mission_sequence(store: &RankCounterStore) -> Result<u64, RankCounterError> {
    store
        .mission
        .as_ref()
        .map(|mission| mission.sequence)
        .ok_or(RankCounterError::NoActiveMission)
}

fn reject_conflicting_count_counter(
    store: &RankCounterStore,
    handle: &RankCounterHandle,
) -> Result<(), RankCounterError> {
    let Some(active) = store.active_count_counter else {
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
    Err(RankCounterError::CountAlreadyControlled { name })
}

fn find_counter<'a>(
    store: &'a RankCounterStore,
    handle: &RankCounterHandle,
) -> Result<&'a RankCounter, RankCounterError> {
    store
        .counters
        .get(&handle.counter_id)
        .filter(|counter| counter.handle.name == handle.name)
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
        .filter(|counter| counter.handle.name == handle.name)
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

fn publish_active_grade(snapshot: &RankCounterSnapshot) {
    let grade = snapshot.grade.map_or(NO_GRADE, super::RankGrade::slot);
    ACTIVE_COUNT_GRADE.store(grade, Ordering::Release);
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
fn reset_for_test() {
    if let Ok(mut store) = lock_store() {
        *store = RankCounterStore::default();
    }
    ACTIVE_COUNT_GRADE.store(NO_GRADE, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{DifficultyId, MissionMode};

    fn mission(sequence: u64) -> MissionSnapshot {
        MissionSnapshot {
            sequence,
            id: "mission_0035".to_string(),
            runtime_id: 35,
            mode: MissionMode::FreeLog,
            difficulty: DifficultyId::Hard,
        }
    }

    fn requirements() -> RankRequirements {
        RankRequirements {
            c: 100,
            b: 200,
            a: 300,
            s: 400,
            s_plus: 500,
        }
    }

    #[test]
    fn counter_is_configured_per_mission_and_publishes_grade() {
        reset_for_test();
        let counter = create_counter("style".to_string()).expect("create counter");
        begin_mission(mission(1));
        use_for_count(&counter, requirements()).expect("use counter");

        let snapshot = add_points(&counter, 450).expect("add points");
        assert_eq!(snapshot.grade, Some(super::super::RankGrade::S));
        assert_eq!(grade_for_hook(), Some(4));

        end_mission(1);
        assert!(add_points(&counter, 1).is_err());
    }
}
