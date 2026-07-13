use std::sync::{OnceLock, RwLock};

use super::{DifficultyId, MissionMode, MissionRefreshError, MissionSnapshot, MissionTransition};

#[derive(Default)]
struct MissionState {
    sequence: u64,
    current: Option<MissionSnapshot>,
}

#[derive(Clone, Copy)]
pub(super) struct ObservedMission {
    pub(super) runtime_id: u16,
    pub(super) mode: MissionMode,
    pub(super) difficulty: DifficultyId,
}

static STATE: OnceLock<RwLock<MissionState>> = OnceLock::new();

pub(super) fn current() -> Option<MissionSnapshot> {
    state().read().ok().and_then(|state| state.current.clone())
}

pub(super) fn update_observed(
    observed: Option<ObservedMission>,
) -> Result<Vec<MissionTransition>, MissionRefreshError> {
    let mut state = state()
        .write()
        .map_err(|_| MissionRefreshError::StateUnavailable)?;
    if is_same_session(state.current.as_ref(), observed.as_ref()) {
        if let (Some(current), Some(observed)) = (state.current.as_mut(), observed) {
            let previous = current.difficulty;
            current.difficulty = observed.difficulty;
            if previous != observed.difficulty {
                return Ok(vec![MissionTransition::DifficultyChanged {
                    mission: current.clone(),
                    previous,
                    current: observed.difficulty,
                }]);
            }
        }
        return Ok(Vec::new());
    }

    let mut transitions = Vec::with_capacity(2);
    if let Some(previous) = state.current.take() {
        transitions.push(MissionTransition::Ended(previous));
    }
    if let Some(observed) = observed {
        state.sequence = state.sequence.saturating_add(1);
        let snapshot = mission_snapshot(state.sequence, observed);
        state.current = Some(snapshot.clone());
        transitions.push(MissionTransition::Started(snapshot));
    }
    Ok(transitions)
}

fn is_same_session(current: Option<&MissionSnapshot>, observed: Option<&ObservedMission>) -> bool {
    current.is_some_and(|current| {
        observed.is_some_and(|observed| {
            current.runtime_id == observed.runtime_id && current.mode == observed.mode
        })
    })
}

fn mission_snapshot(sequence: u64, observed: ObservedMission) -> MissionSnapshot {
    MissionSnapshot {
        sequence,
        id: format!("mission_{:04}", observed.runtime_id),
        runtime_id: observed.runtime_id,
        mode: observed.mode,
        difficulty: observed.difficulty,
    }
}

fn state() -> &'static RwLock<MissionState> {
    STATE.get_or_init(|| RwLock::new(MissionState::default()))
}

#[cfg(test)]
pub(super) fn reset_for_test() {
    if let Ok(mut state) = state().write() {
        *state = MissionState::default();
    }
}
